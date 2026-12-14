pub(crate) mod cache;
pub(crate) use cache::Cache;

mod atlas;

#[cfg(feature = "image")]
mod raster;

#[cfg(feature = "svg")]
mod vector;

use crate::Buffer;
use crate::core::border;
use crate::core::image::FilterMethod;
use crate::core::{Rectangle, Size, Transformation};
use crate::graphics::Shell;
use crate::nudge;

use bytemuck::{Pod, Zeroable};

use std::mem;
use std::sync::Arc;

pub use crate::graphics::Image;

pub type Batch = Vec<Image>;

#[derive(Debug, Clone)]
pub struct Pipeline {
    raw: wgpu::RenderPipeline,
    backend: wgpu::Backend,
    nearest_sampler: wgpu::Sampler,
    linear_sampler: wgpu::Sampler,
    texture_layout: wgpu::BindGroupLayout,
    constant_layout: wgpu::BindGroupLayout,
}

impl Pipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, backend: wgpu::Backend) -> Self {
        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            min_filter: wgpu::FilterMode::Nearest,
            mag_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let constant_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("iced_wgpu::image constants layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(mem::size_of::<Uniforms>() as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("iced_wgpu::image texture atlas layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            }],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("iced_wgpu::image pipeline layout"),
            bind_group_layouts: &[Some(&constant_layout), Some(&texture_layout)],
            immediate_size: 0,
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("iced_wgpu image shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(concat!(
                include_str!("../shader/vertex.wgsl"),
                "\n",
                include_str!("../shader/color.wgsl"),
                "\n",
                include_str!("../shader/image.wgsl"),
            ))),
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("iced_wgpu::image pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array!(
                        // Center
                        0 => Float32x2,
                        // Clip bounds
                        1 => Float32x4,
                        // Border radius
                        2 => Float32x4,
                        // Tile
                        3 => Float32x4,
                        // Rotation
                        4 => Float32,
                        // Opacity
                        5 => Float32,
                        // Atlas position
                        6 => Float32x2,
                        // Atlas scale
                        7 => Float32x2,
                        // Layer
                        8 => Sint32,
                    ),
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Cw,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        Pipeline {
            raw: pipeline,
            backend,
            nearest_sampler,
            linear_sampler,
            texture_layout,
            constant_layout,
        }
    }

    pub fn create_cache(&self, device: &wgpu::Device, queue: &wgpu::Queue, shell: &Shell) -> Cache {
        Cache::new(
            device,
            queue,
            self.backend,
            self.texture_layout.clone(),
            shell,
        )
    }
}

#[derive(Default)]
pub struct State {
    layers: Vec<Layer>,
    prepare_layer: usize,
    instances: Vec<Instance>,
}

impl State {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn prepare(
        &mut self,
        pipeline: &Pipeline,
        device: &wgpu::Device,
        belt: &mut wgpu::util::StagingBelt,
        encoder: &mut wgpu::CommandEncoder,
        cache: &mut Cache,
        images: &Batch,
        transformation: Transformation,
        scale: f32,
    ) {
        if self.layers.len() <= self.prepare_layer {
            self.layers.push(Layer::new(
                device,
                &pipeline.constant_layout,
                &pipeline.nearest_sampler,
                &pipeline.linear_sampler,
            ));
        }

        let layer = &mut self.layers[self.prepare_layer];

        for image in images {
            match &image {
                #[cfg(feature = "image")]
                Image::Raster {
                    image,
                    bounds,
                    clip_bounds,
                } => {
                    // `bounds` and `clip_bounds` can have negative coordinates,
                    // as content can be scrolled out of view; they are clipped
                    // by the pass's scissor afterwards.
                    let bounds = nudge::round(*bounds * scale);
                    let clip_bounds = nudge::round(*clip_bounds * scale);

                    if bounds.width < 1.0 || bounds.height < 1.0 {
                        continue;
                    }

                    if let Some((atlas_entry, bind_group)) =
                        cache.upload_raster(device, encoder, belt, &image.handle)
                    {
                        let start = self.instances.len();

                        add_instances(
                            bounds,
                            clip_bounds,
                            image.border_radius * scale,
                            f32::from(image.rotation),
                            image.opacity,
                            atlas_entry,
                            &mut self.instances,
                        );

                        layer.push(
                            bind_group,
                            image.filter_method,
                            self.instances.len() - start,
                        );
                    }
                }
                #[cfg(not(feature = "image"))]
                Image::Raster { .. } => continue,

                #[cfg(feature = "svg")]
                Image::Vector {
                    svg,
                    bounds,
                    clip_bounds,
                } => {
                    // `bounds` and `clip_bounds` can have negative coordinates,
                    // as content can be scrolled out of view; they are clipped
                    // by the pass's scissor afterwards.
                    let bounds = nudge::round(*bounds * scale);
                    let clip_bounds = nudge::round(*clip_bounds * scale);

                    if bounds.width < 1.0 || bounds.height < 1.0 {
                        continue;
                    }

                    if let Some((atlas_entry, bind_group)) = cache.upload_vector(
                        device,
                        encoder,
                        belt,
                        &svg.handle,
                        svg.color,
                        Size::new(bounds.width as u32, bounds.height as u32),
                    ) {
                        let start = self.instances.len();

                        add_instances(
                            bounds,
                            clip_bounds,
                            border::radius(0),
                            f32::from(svg.rotation),
                            svg.opacity,
                            atlas_entry,
                            &mut self.instances,
                        );

                        layer.push(
                            bind_group,
                            FilterMethod::Nearest,
                            self.instances.len() - start,
                        );
                    }
                }
                #[cfg(not(feature = "svg"))]
                Image::Vector { .. } => continue,
            }
        }

        layer.prepare(device, encoder, belt, transformation, &self.instances);

        self.prepare_layer += 1;
        self.instances.clear();
    }

    pub fn render<'a>(
        &'a self,
        pipeline: &'a Pipeline,
        layer: usize,
        bounds: Rectangle<u32>,
        render_pass: &mut wgpu::RenderPass<'a>,
    ) {
        if let Some(layer) = self.layers.get(layer) {
            render_pass.set_pipeline(&pipeline.raw);

            render_pass.set_scissor_rect(bounds.x, bounds.y, bounds.width, bounds.height);

            layer.render(render_pass);
        }
    }

    pub fn trim(&mut self) {
        for layer in &mut self.layers[..self.prepare_layer] {
            layer.clear();
        }

        self.prepare_layer = 0;
    }
}

#[derive(Debug)]
struct Layer {
    uniforms: wgpu::Buffer,
    instances: Buffer<Instance>,
    groups: Vec<Group>,
    nearest_layout: wgpu::BindGroup,
    linear_layout: wgpu::BindGroup,
}

#[derive(Debug, PartialEq, Eq)]
struct Group<A = Arc<wgpu::BindGroup>> {
    atlas: A,
    filter: FilterMethod,
    instance_count: usize,
}

fn push_group<A: PartialEq + Clone>(
    groups: &mut Vec<Group<A>>,
    atlas: &A,
    filter: FilterMethod,
    count: usize,
) {
    if count == 0 {
        return;
    }

    if let Some(last) = groups.last_mut()
        && last.filter == filter
        && &last.atlas == atlas
    {
        last.instance_count += count;
    } else {
        groups.push(Group {
            atlas: atlas.clone(),
            filter,
            instance_count: count,
        });
    }
}

impl Layer {
    fn new(
        device: &wgpu::Device,
        constant_layout: &wgpu::BindGroupLayout,
        nearest_sampler: &wgpu::Sampler,
        linear_sampler: &wgpu::Sampler,
    ) -> Self {
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("iced_wgpu::image uniforms buffer"),
            size: mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let instances = Buffer::new(
            device,
            "iced_wgpu::image instance buffer",
            Instance::INITIAL,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        );

        let nearest_layout = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("iced_wgpu::image constants bind group"),
            layout: constant_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniforms,
                        offset: 0,
                        size: None,
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(nearest_sampler),
                },
            ],
        });

        let linear_layout = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("iced_wgpu::image constants bind group"),
            layout: constant_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniforms,
                        offset: 0,
                        size: None,
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(linear_sampler),
                },
            ],
        });

        Self {
            uniforms,
            instances,
            groups: Vec::new(),
            nearest_layout,
            linear_layout,
        }
    }

    fn prepare(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        belt: &mut wgpu::util::StagingBelt,
        transformation: Transformation,
        instances: &[Instance],
    ) {
        let uniforms = Uniforms {
            transform: transformation.into(),
        };

        let bytes = bytemuck::bytes_of(&uniforms);

        belt.write_buffer(
            encoder,
            &self.uniforms,
            0,
            (bytes.len() as u64).try_into().expect("Sized uniforms"),
        )
        .copy_from_slice(bytes);

        let _ = self.instances.resize(device, instances.len());

        if !instances.is_empty() {
            let _ = self.instances.write(encoder, belt, 0, instances);
        }
    }

    fn push(&mut self, atlas: &Arc<wgpu::BindGroup>, filter: FilterMethod, count: usize) {
        push_group(&mut self.groups, atlas, filter, count);
    }

    fn render<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>) {
        if self.groups.is_empty() {
            return;
        }

        render_pass.set_vertex_buffer(0, self.instances.slice(..));

        let mut offset = 0;
        let mut current_filter = None;
        let mut current_atlas: Option<&Arc<wgpu::BindGroup>> = None;

        for group in &self.groups {
            if current_filter != Some(group.filter) {
                let layout = match group.filter {
                    FilterMethod::Nearest => &self.nearest_layout,
                    FilterMethod::Linear => &self.linear_layout,
                };

                render_pass.set_bind_group(0, layout, &[]);
                current_filter = Some(group.filter);
            }

            if current_atlas != Some(&group.atlas) {
                render_pass.set_bind_group(1, group.atlas.as_ref(), &[]);
                current_atlas = Some(&group.atlas);
            }

            render_pass.draw(0..6, offset..offset + group.instance_count as u32);

            offset += group.instance_count as u32;
        }
    }

    fn clear(&mut self) {
        self.groups.clear();
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Zeroable, Pod)]
struct Instance {
    _center: [f32; 2],
    _clip_bounds: [f32; 4],
    _border_radius: [f32; 4],
    _tile: [f32; 4],
    _rotation: f32,
    _opacity: f32,
    _position_in_atlas: [f32; 2],
    _size_in_atlas: [f32; 2],
    _layer: u32,
}

impl Instance {
    pub const INITIAL: usize = 20;
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Zeroable, Pod)]
struct Uniforms {
    transform: [f32; 16],
}

fn add_instances(
    bounds: Rectangle,
    clip_bounds: Rectangle,
    border_radius: border::Radius,
    rotation: f32,
    opacity: f32,
    entry: &atlas::Entry,
    instances: &mut Vec<Instance>,
) {
    let center = [
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    ];

    let clip_bounds = [
        clip_bounds.x,
        clip_bounds.y,
        clip_bounds.width,
        clip_bounds.height,
    ];

    let border_radius = border_radius.into();

    match entry {
        atlas::Entry::Contiguous(allocation) => {
            add_instance(
                center,
                clip_bounds,
                border_radius,
                [bounds.x, bounds.y, bounds.width, bounds.height],
                rotation,
                opacity,
                allocation,
                instances,
            );
        }
        atlas::Entry::Fragmented { fragments, size } => {
            let scaling_x = bounds.width / size.width as f32;
            let scaling_y = bounds.height / size.height as f32;

            for fragment in fragments {
                let allocation = &fragment.allocation;
                let (fragment_x, fragment_y) = fragment.position;

                let Size {
                    width: fragment_width,
                    height: fragment_height,
                } = allocation.size();

                let tile = [
                    bounds.x + fragment_x as f32 * scaling_x,
                    bounds.y + fragment_y as f32 * scaling_y,
                    fragment_width as f32 * scaling_x,
                    fragment_height as f32 * scaling_y,
                ];

                add_instance(
                    center,
                    clip_bounds,
                    border_radius,
                    tile,
                    rotation,
                    opacity,
                    allocation,
                    instances,
                );
            }
        }
    }
}

#[inline]
fn add_instance(
    center: [f32; 2],
    clip_bounds: [f32; 4],
    border_radius: [f32; 4],
    tile: [f32; 4],
    rotation: f32,
    opacity: f32,
    allocation: &atlas::Allocation,
    instances: &mut Vec<Instance>,
) {
    let (x, y) = allocation.position();
    let Size { width, height } = allocation.size();
    let layer = allocation.layer();
    let atlas_size = allocation.atlas_size();

    let instance = Instance {
        _center: center,
        _clip_bounds: clip_bounds,
        _border_radius: border_radius,
        _tile: tile,
        _rotation: rotation,
        _opacity: opacity,
        _position_in_atlas: [x as f32 / atlas_size as f32, y as f32 / atlas_size as f32],
        _size_in_atlas: [
            width as f32 / atlas_size as f32,
            height as f32 / atlas_size as f32,
        ],
        _layer: layer as u32,
    };

    instances.push(instance);
}

#[cfg(test)]
mod tests {
    use super::{FilterMethod, Group, push_group};

    #[test]
    fn groups_preserve_submission_order_and_coalesce_adjacent_matches() {
        let mut groups = Vec::new();

        push_group(&mut groups, &"atlas_a", FilterMethod::Linear, 2);
        push_group(&mut groups, &"atlas_a", FilterMethod::Linear, 3);
        push_group(&mut groups, &"atlas_a", FilterMethod::Nearest, 1);
        push_group(&mut groups, &"atlas_b", FilterMethod::Nearest, 4);
        push_group(&mut groups, &"atlas_b", FilterMethod::Linear, 0);
        push_group(&mut groups, &"atlas_b", FilterMethod::Linear, 2);

        assert_eq!(
            groups,
            vec![
                Group {
                    atlas: "atlas_a",
                    filter: FilterMethod::Linear,
                    instance_count: 5,
                },
                Group {
                    atlas: "atlas_a",
                    filter: FilterMethod::Nearest,
                    instance_count: 1,
                },
                Group {
                    atlas: "atlas_b",
                    filter: FilterMethod::Nearest,
                    instance_count: 4,
                },
                Group {
                    atlas: "atlas_b",
                    filter: FilterMethod::Linear,
                    instance_count: 2,
                },
            ]
        );
    }

    #[cfg(all(feature = "image", feature = "svg"))]
    #[test]
    fn svg_over_linear_raster_preserves_submission_order() {
        use crate::Renderer;
        use crate::core::image::{self, Renderer as _};
        use crate::core::renderer::{self, Renderer as _};
        use crate::core::svg::{self, Renderer as _};
        use crate::core::{Color, Rectangle, Size};

        use std::future::Future;
        use std::pin::pin;
        use std::sync::Arc;
        use std::task::{Context, Poll, Wake, Waker};
        use std::thread::{self, Thread};

        fn block_on<F: Future>(future: F) -> F::Output {
            struct ThreadWaker(Thread);

            impl Wake for ThreadWaker {
                fn wake(self: Arc<Self>) {
                    self.0.unpark();
                }
            }

            let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
            let mut cx = Context::from_waker(&waker);
            let mut future = pin!(future);

            loop {
                match future.as_mut().poll(&mut cx) {
                    Poll::Ready(output) => return output,
                    Poll::Pending => thread::park(),
                }
            }
        }

        let Some(mut renderer) = block_on(<Renderer as renderer::Headless>::new(
            renderer::Settings::default(),
            Some("wgpu"),
        )) else {
            return;
        };

        let size = Size::new(16u32, 16u32);
        let bounds = Rectangle::with_size(Size::new(16.0, 16.0));

        // 16x16 opaque red raster image (default FilterMethod::Linear)
        let red_pixels: Vec<u8> = [255u8, 0, 0, 255].repeat(16 * 16);
        let raster_handle = image::Handle::from_rgba(16, 16, red_pixels);
        let _allocation = renderer
            .load_image(&raster_handle)
            .expect("load red raster image");

        // 16x16 opaque blue raster image (default FilterMethod::Linear)
        let blue_pixels: Vec<u8> = [0u8, 0, 255, 255].repeat(16 * 16);
        let blue_handle = image::Handle::from_rgba(16, 16, blue_pixels);
        let _blue_allocation = renderer
            .load_image(&blue_handle)
            .expect("load blue raster image");

        // 16x16 opaque green SVG (uses FilterMethod::Nearest)
        let green_svg = svg::Handle::from_memory(
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#00ff00"/></svg>"##,
        );

        let center = (8 * 16 + 8) * 4;

        // Exact scenario from #3512: quad + linear raster in base layer,
        // then an SVG in a new layer with matching bounds (which Stack::merge
        // combines into one layer).
        renderer.reset(bounds);
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                ..renderer::Quad::default()
            },
            Color::from_rgb(0.2, 0.2, 0.2),
        );
        renderer.draw_image(image::Image::new(raster_handle.clone()), bounds, bounds);
        renderer.with_layer(bounds, |renderer| {
            renderer.draw_svg(svg::Svg::new(green_svg.clone()), bounds, bounds);
        });

        let pixels =
            <Renderer as renderer::Headless>::screenshot(&mut renderer, size, 1.0, Color::BLACK);
        let pixel = &pixels[center..center + 4];
        assert!(
            pixel[1] > 200 && pixel[0] < 50,
            "expected green SVG over red linear raster, got RGBA {pixel:?}"
        );

        // Interleaved in a single layer: red linear -> green SVG -> blue linear.
        renderer.reset(bounds);
        renderer.draw_image(image::Image::new(raster_handle), bounds, bounds);
        renderer.draw_svg(svg::Svg::new(green_svg), bounds, bounds);
        renderer.draw_image(image::Image::new(blue_handle), bounds, bounds);

        let pixels =
            <Renderer as renderer::Headless>::screenshot(&mut renderer, size, 1.0, Color::BLACK);
        let pixel = &pixels[center..center + 4];
        assert!(
            pixel[2] > 200 && pixel[0] < 50 && pixel[1] < 50,
            "expected blue linear raster over green SVG, got RGBA {pixel:?}"
        );
    }
}
