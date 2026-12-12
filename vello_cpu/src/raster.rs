use crate::core::image as raster;
use crate::core::{Color, Image, Rectangle, Size};
use crate::graphics;

use rustc_hash::{FxHashMap, FxHashSet};

use std::cell::RefCell;
use std::collections::hash_map;
use std::sync::Arc;

#[derive(Debug)]
pub struct Pipeline {
    cache: RefCell<Cache>,
}

impl Pipeline {
    pub fn new() -> Self {
        Self {
            cache: RefCell::new(Cache::default()),
        }
    }

    pub fn load(&self, handle: &raster::Handle) -> Result<raster::Allocation, raster::Error> {
        let mut cache = self.cache.borrow_mut();

        let size = match cache.allocate(handle) {
            Ok(Memory::Loaded { size, .. }) => *size,
            Ok(Memory::Error(error)) | Err(error) => return Err(error.clone()),
        };

        #[allow(unsafe_code)]
        Ok(unsafe { raster::allocate(handle, size) })
    }

    pub fn dimensions(&self, handle: &raster::Handle) -> Option<Size<u32>> {
        let mut cache = self.cache.borrow_mut();

        match cache.allocate(handle) {
            Ok(Memory::Loaded { size, .. }) => Some(*size),
            Ok(Memory::Error(_)) | Err(_) => None,
        }
    }

    pub fn draw(
        &mut self,
        image: &Image,
        bounds: Rectangle,
        renderer: &mut vello_cpu::RenderContext,
        scale_factor: f32,
    ) {
        let mut cache = self.cache.borrow_mut();

        let Ok(Memory::Loaded { pixmap, .. }) = cache.allocate(&image.handle) else {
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
                image: vello_cpu::ImageSource::Pixmap(pixmap.clone()),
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

    pub fn trim_cache(&mut self) {
        self.cache.borrow_mut().trim();
    }
}

#[derive(Debug, Default)]
struct Cache {
    entries: FxHashMap<raster::Id, Memory>,
    hits: FxHashSet<raster::Id>,
}

impl Cache {
    pub fn allocate(&mut self, handle: &raster::Handle) -> Result<&Memory, &raster::Error> {
        let id = handle.id();

        let memory = match self.entries.entry(id) {
            hash_map::Entry::Occupied(entry) => {
                let _ = self.hits.insert(id);

                entry.into_mut()
            }
            hash_map::Entry::Vacant(entry) => {
                let _ = self.hits.insert(id);

                entry.insert(Self::load(handle))
            }
        };

        match memory {
            memory @ Memory::Loaded { .. } => Ok(memory),
            Memory::Error(error) => Err(error),
        }
    }

    fn load(handle: &raster::Handle) -> Memory {
        match graphics::image::load(handle) {
            Ok(image) => {
                let size = Size::new(image.width(), image.height());

                match Self::rasterize(image) {
                    Ok(pixmap) => Memory::Loaded { size, pixmap },
                    Err(error) => Memory::Error(error),
                }
            }
            Err(error) => Memory::Error(error),
        }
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

    fn trim(&mut self) {
        self.entries.retain(|key, _| self.hits.contains(key));
        self.hits.clear();
    }
}

#[derive(Debug)]
enum Memory {
    Loaded {
        size: Size<u32>,
        pixmap: Arc<vello_cpu::Pixmap>,
    },
    Error(raster::Error),
}
