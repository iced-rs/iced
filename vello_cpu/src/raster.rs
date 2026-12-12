use crate::core::image as raster;
use crate::core::{Color, Image, Rectangle, Size};
use crate::graphics;

use rustc_hash::{FxHashMap, FxHashSet};

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::Weak;

#[cfg(feature = "image")]
use worker::Worker;

type Callback = Box<dyn FnOnce(Result<raster::Allocation, raster::Error>) + Send>;

pub struct Pipeline {
    cache: RefCell<Cache>,
}

impl Pipeline {
    pub fn new(shell: graphics::Shell) -> Self {
        Self {
            cache: RefCell::new(Cache::new(shell)),
        }
    }

    pub fn load(&self, handle: &raster::Handle) -> Result<raster::Allocation, raster::Error> {
        self.cache.borrow_mut().load(handle)
    }

    pub fn dimensions(&self, handle: &raster::Handle) -> Option<Size<u32>> {
        self.cache.borrow_mut().measure(handle)
    }

    pub fn allocate_image(
        &self,
        handle: &raster::Handle,
        callback: impl FnOnce(Result<raster::Allocation, raster::Error>) + Send + 'static,
    ) {
        self.cache.borrow_mut().allocate_image(handle, callback);
    }

    pub fn draw(
        &mut self,
        image: &Image,
        bounds: Rectangle,
        renderer: &mut vello_cpu::RenderContext,
        scale_factor: f32,
    ) {
        let Some(pixmap) = self.cache.borrow_mut().pixmap(&image.handle) else {
            return;
        };

        let width = f32::from(pixmap.width());
        let height = f32::from(pixmap.height());
        let width_scale = bounds.width / width;
        let height_scale = bounds.height / height;

        let transform = vello_cpu::kurbo::Affine::translate(vello_cpu::kurbo::Vec2::new(
            -f64::from(width) / 2.0,
            -f64::from(height) / 2.0,
        ))
        .then_rotate(f64::from(image.rotation.0))
        .then_translate(vello_cpu::kurbo::Vec2::new(
            f64::from(width) / 2.0,
            f64::from(height) / 2.0,
        ))
        .then_scale_non_uniform(f64::from(width_scale), f64::from(height_scale))
        .then_translate(vello_cpu::kurbo::Vec2::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
        ))
        .then_scale(f64::from(scale_factor));

        let quality = match image.filter_method {
            raster::FilterMethod::Linear => vello_cpu::peniko::ImageQuality::Medium,
            raster::FilterMethod::Nearest => vello_cpu::peniko::ImageQuality::Low,
        };

        renderer.set_paint(vello_cpu::peniko::Brush::Image(
            vello_cpu::peniko::ImageBrush {
                image: vello_cpu::ImageSource::Pixmap(pixmap),
                sampler: vello_cpu::peniko::ImageSampler::new()
                    .with_quality(quality)
                    .with_alpha(image.opacity),
            },
        ));

        renderer.set_transform(transform);

        renderer.fill_rect(&crate::into_rect(Rectangle {
            x: 0.0,
            y: 0.0,
            width,
            height,
        }));

        renderer.reset_transform();
    }

    pub fn receive(&mut self) {
        self.cache.borrow_mut().receive();
    }

    pub fn trim_cache(&mut self) {
        self.cache.borrow_mut().trim();
    }
}

struct Cache {
    entries: FxHashMap<raster::Id, Memory>,
    pending: FxHashMap<raster::Id, Vec<Callback>>,
    hits: FxHashSet<raster::Id>,
    worker: Worker,
}

impl Cache {
    fn new(shell: graphics::Shell) -> Self {
        Self {
            entries: FxHashMap::default(),
            pending: FxHashMap::default(),
            hits: FxHashSet::default(),
            worker: Worker::new(shell),
        }
    }

    fn load(&mut self, handle: &raster::Handle) -> Result<raster::Allocation, raster::Error> {
        self.receive();

        let id = handle.id();

        let memory = self
            .entries
            .entry(id)
            .or_insert_with(|| match decode(handle) {
                Ok((size, pixmap)) => Memory::Loaded(Raster {
                    handle: handle.clone(),
                    size,
                    pixmap,
                    allocation: None,
                }),
                Err(error) => Memory::Error(error),
            });

        let _ = self.hits.insert(id);

        match memory {
            Memory::Loaded(raster) => Ok(raster.allocate()),
            Memory::Error(error) => Err(error.clone()),
        }
    }

    fn measure(&mut self, handle: &raster::Handle) -> Option<Size<u32>> {
        self.receive();

        let id = handle.id();

        if !self.entries.contains_key(&id) {
            self.request(handle);
        }

        let _ = self.hits.insert(id);

        match self.entries.get(&id)? {
            Memory::Loaded(raster) => Some(raster.size),
            Memory::Error(_) => None,
        }
    }

    fn pixmap(&mut self, handle: &raster::Handle) -> Option<Arc<vello_cpu::Pixmap>> {
        self.receive();

        let id = handle.id();

        if !self.entries.contains_key(&id) {
            self.request(handle);
        }

        let _ = self.hits.insert(id);

        match self.entries.get(&id)? {
            Memory::Loaded(raster) => Some(raster.pixmap.clone()),
            Memory::Error(_) => None,
        }
    }

    fn allocate_image(
        &mut self,
        handle: &raster::Handle,
        callback: impl FnOnce(Result<raster::Allocation, raster::Error>) + Send + 'static,
    ) {
        self.receive();

        let id = handle.id();

        if let Some(callbacks) = self.pending.get_mut(&id) {
            callbacks.push(Box::new(callback));
            return;
        }

        if let Some(Memory::Loaded(raster)) = self.entries.get_mut(&id) {
            let allocation = raster.allocate();

            callback(Ok(allocation));
            return;
        }

        if let Some(Memory::Error(error)) = self.entries.get(&id) {
            callback(Err(error.clone()));
            return;
        }

        let _ = self.pending.insert(id, vec![Box::new(callback)]);

        self.worker.load(handle, true);
    }

    fn request(&mut self, handle: &raster::Handle) {
        let id = handle.id();

        if !self.pending.contains_key(&id) {
            let _ = self.pending.insert(id, Vec::new());

            self.worker.load(handle, false);
        }
    }

    fn receive(&mut self) {
        while let Ok(work) = self.worker.try_recv() {
            let id = work.handle().id();

            match work {
                worker::Work::Loaded {
                    handle,
                    size,
                    pixmap,
                } => {
                    let mut raster = Raster {
                        handle: handle.clone(),
                        size,
                        pixmap,
                        allocation: None,
                    };

                    let callbacks = self.pending.remove(&id);

                    if let Some(callbacks) = callbacks {
                        let allocation = raster.allocate();

                        for callback in callbacks {
                            callback(Ok(allocation.clone()));
                        }
                    }

                    let _ = self.entries.insert(id, Memory::Loaded(raster));
                }
                worker::Work::Error { handle: _, error } => {
                    let _ = self.entries.insert(id, Memory::Error(error.clone()));

                    let callbacks = self.pending.remove(&id);

                    if let Some(callbacks) = callbacks {
                        for callback in callbacks {
                            callback(Err(error.clone()));
                        }
                    }
                }
            }
        }
    }

    fn trim(&mut self) {
        let hits = &self.hits;

        self.entries.retain(|id, memory| {
            if let Memory::Loaded(raster) = memory
                && raster
                    .allocation
                    .as_ref()
                    .is_some_and(|allocation| allocation.strong_count() > 0)
            {
                return true;
            }

            hits.contains(id)
        });

        self.hits.clear();

        self.receive();
    }
}

fn decode(handle: &raster::Handle) -> Result<(Size<u32>, Arc<vello_cpu::Pixmap>), raster::Error> {
    let image = graphics::image::load(handle)?;
    let size = Size::new(image.width(), image.height());

    Ok((size, rasterize(image)?))
}

fn rasterize(image: graphics::image::Buffer) -> Result<Arc<vello_cpu::Pixmap>, raster::Error> {
    if image.width() == 0 || image.height() == 0 {
        return Err(raster::Error::Empty);
    }

    let mut buffer = vello_cpu::Pixmap::new(image.width() as u16, image.height() as u16);

    for (i, pixel) in image.pixels().enumerate() {
        let [r, g, b, a] = pixel.0;

        let x = (i as u32 % image.width()) as u16;
        let y = (i as u32 / image.width()) as u16;

        let color = crate::into_color(Color::from_rgba8(r, g, b, f32::from(a) / 255.0))
            .premultiply()
            .to_rgba8();

        buffer.set_pixel(x, y, color);
    }

    Ok(Arc::new(buffer))
}

enum Memory {
    Loaded(Raster),
    Error(raster::Error),
}

struct Raster {
    handle: raster::Handle,
    size: Size<u32>,
    pixmap: Arc<vello_cpu::Pixmap>,
    allocation: Option<Weak<raster::Memory>>,
}

impl Raster {
    fn allocate(&mut self) -> raster::Allocation {
        if let Some(allocation) = self
            .allocation
            .as_ref()
            .and_then(raster::Allocation::upgrade)
        {
            return allocation;
        }

        #[allow(unsafe_code)]
        let fresh = unsafe { raster::allocate(&self.handle, self.size) };

        self.allocation = Some(fresh.downgrade());

        fresh
    }
}

#[cfg(feature = "image")]
mod worker {
    use super::decode;
    use crate::core::Size;
    use crate::core::image as raster;
    use crate::graphics;

    use std::sync::Arc;
    use std::sync::mpsc;
    use std::thread;

    pub struct Worker {
        jobs: mpsc::SyncSender<Job>,
        quit: mpsc::SyncSender<()>,
        work: mpsc::Receiver<Work>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl Worker {
        pub fn new(shell: graphics::Shell) -> Self {
            let (jobs, jobs_receiver) = mpsc::sync_channel(1_000);
            let (quit, quit_receiver) = mpsc::sync_channel(1);
            let (work, work_receiver) = mpsc::sync_channel(1_000);

            let handle = thread::spawn(move || run(shell, jobs_receiver, quit_receiver, work));

            Self {
                jobs,
                quit,
                work: work_receiver,
                handle: Some(handle),
            }
        }

        pub fn load(&self, handle: &raster::Handle, is_allocation: bool) {
            let _ = self.jobs.send(Job::Load {
                handle: handle.clone(),
                is_allocation,
            });
        }

        pub fn try_recv(&self) -> Result<Work, mpsc::TryRecvError> {
            self.work.try_recv()
        }
    }

    impl Drop for Worker {
        fn drop(&mut self) {
            let _ = self.quit.try_send(());
            let _ = self.jobs.send(Job::Quit);
            let _ = self.handle.take().map(thread::JoinHandle::join);
        }
    }

    enum Job {
        Load {
            handle: raster::Handle,
            is_allocation: bool,
        },
        Quit,
    }

    pub enum Work {
        Loaded {
            handle: raster::Handle,
            size: Size<u32>,
            pixmap: Arc<vello_cpu::Pixmap>,
        },
        Error {
            handle: raster::Handle,
            error: raster::Error,
        },
    }

    impl Work {
        pub fn handle(&self) -> &raster::Handle {
            match self {
                Work::Loaded { handle, .. } | Work::Error { handle, .. } => handle,
            }
        }
    }

    fn run(
        shell: graphics::Shell,
        jobs: mpsc::Receiver<Job>,
        quit: mpsc::Receiver<()>,
        output: mpsc::SyncSender<Work>,
    ) {
        loop {
            if quit.try_recv().is_ok() {
                return;
            }

            let Ok(job) = jobs.recv() else {
                return;
            };

            match job {
                Job::Load {
                    handle,
                    is_allocation,
                } => {
                    let work = match decode(&handle) {
                        Ok((size, pixmap)) => Work::Loaded {
                            handle: handle.clone(),
                            size,
                            pixmap,
                        },
                        Err(error) => Work::Error {
                            handle: handle.clone(),
                            error,
                        },
                    };

                    let _ = output.send(work);

                    if is_allocation {
                        shell.tick();
                    } else {
                        shell.invalidate_layout();
                    }
                }
                Job::Quit => return,
            }
        }
    }
}
