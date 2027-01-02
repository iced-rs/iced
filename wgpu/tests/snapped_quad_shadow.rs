//! Integration tests verifying snapped quads with shadows stay aligned to the pixel grid.

use bytemuck::{Pod, Zeroable};
use std::future::Future;
use std::pin::pin;
use std::sync::mpsc;
use std::task::{Context, Poll, Waker};
use wgpu::util::DeviceExt;

const WIDTH: u32 = 160;
const HEIGHT: u32 = 120;
const SCALE: f32 = 1.25;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    transform: [f32; 16],
    scale: f32,
    _padding: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SolidInstance {
    color: [f32; 4],
    pos: [f32; 2],
    size: [f32; 2],
    border_color: [f32; 4],
    border_radius: [f32; 4],
    border_width: f32,
    shadow_color: [f32; 4],
    shadow_offset: [f32; 2],
    shadow_blur_radius: f32,
    snap: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GradientInstance {
    colors_1: [u32; 4],
    colors_2: [u32; 4],
    colors_3: [u32; 4],
    colors_4: [u32; 4],
    offsets: [u32; 4],
    direction: [f32; 4],
    pos: [f32; 2],
    size: [f32; 2],
    border_color: [f32; 4],
    border_radius: [f32; 4],
    border_width: f32,
    shadow_color: [f32; 4],
    shadow_offset: [f32; 2],
    shadow_blur_radius: f32,
    snap: u32,
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);

    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

fn orthographic(width: u32, height: u32) -> [f32; 16] {
    let w = width as f32;
    let h = height as f32;
    [
        2.0 / w,
        0.0,
        0.0,
        0.0,
        0.0,
        -2.0 / h,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
        -1.0,
        1.0,
        0.0,
        1.0,
    ]
}

const F16_ZERO: u32 = 0x0000;
const F16_ONE: u32 = 0x3C00;
const F16_TWO: u32 = 0x4000;

fn pack_f16_pair(first: u32, second: u32) -> u32 {
    (first << 16) | second
}

fn create_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        force_fallback_adapter: false,
        compatible_surface: None,
        apply_limit_buckets: false,
    }))
    .or_else(|_| {
        block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: true,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
    })
    .ok()?;

    block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}

fn render_and_readback(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    wgsl: &'static str,
    entry_vs: &str,
    entry_fs: &str,
    instance_bytes: &[u8],
    stride: u64,
    attrs: &[wgpu::VertexAttribute],
) -> (u32, Vec<u8>) {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("snapped_quad_shadow.target"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("snapped_quad_shadow.uniforms_layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size_of::<Uniforms>() as u64),
            },
            count: None,
        }],
    });

    let uniforms = Uniforms {
        transform: orthographic(WIDTH, HEIGHT),
        scale: SCALE,
        _padding: [0.0; 3],
    };
    let uniforms_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("snapped_quad_shadow.uniforms"),
        contents: bytemuck::bytes_of(&uniforms),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("snapped_quad_shadow.bind_group"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniforms_buffer.as_entire_binding(),
        }],
    });

    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("snapped_quad_shadow.instances"),
        contents: instance_bytes,
        usage: wgpu::BufferUsages::VERTEX,
    });

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("snapped_quad_shadow.shader"),
        source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(wgsl)),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("snapped_quad_shadow.pipeline_layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("snapped_quad_shadow.pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some(entry_vs),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: stride,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: attrs,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(entry_fs),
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
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("snapped_quad_shadow.pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.set_vertex_buffer(0, vertex_buffer.slice(..));
        pass.draw(0..6, 0..1);
    }

    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let bytes_per_row = (WIDTH * 4).div_ceil(align) * align;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("snapped_quad_shadow.readback"),
        size: u64::from(bytes_per_row * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(HEIGHT),
            },
        },
        wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
    );

    let _ = queue.submit([encoder.finish()]);
    let slice = readback.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    rx.recv().expect("map channel").expect("map buffer");

    let data = slice.get_mapped_range().expect("mapped range").to_vec();
    readback.unmap();
    (bytes_per_row, data)
}

fn pixel(data: &[u8], bytes_per_row: u32, x: u32, y: u32) -> [u8; 4] {
    let idx = (y * bytes_per_row + x * 4) as usize;
    [data[idx], data[idx + 1], data[idx + 2], data[idx + 3]]
}

fn assert_snapped_edges(bytes_per_row: u32, data: &[u8], label: &str) {
    // Logical (16, 16) + (80, 60) at 1.25x maps to physical [20, 120) x [20, 95).
    // Shadow is pure blue with fractional physical offset (1.25) and blur (2.5); the quad is
    // opaque red and must cover its snapped edges cleanly with no red leaking outside.
    for (name, (x, y)) in [
        ("left", (20, 57)),
        ("right", (119, 57)),
        ("top", (70, 20)),
        ("bottom", (70, 94)),
    ] {
        let p = pixel(data, bytes_per_row, x, y);
        assert!(
            p[0] >= 253 && p[2] <= 2 && p[3] == 255,
            "{label} {name} interior edge ({x}, {y}) not crisp: {p:?}"
        );
    }

    for (name, (x, y)) in [
        ("outside-left", (19, 57)),
        ("outside-right", (120, 57)),
        ("outside-top", (70, 19)),
        ("outside-bottom", (70, 95)),
    ] {
        let p = pixel(data, bytes_per_row, x, y);
        assert!(
            p[0] <= 2,
            "{label} {name} ({x}, {y}) bled quad color outside snapped edge: {p:?}"
        );
    }
}

#[test]
fn snapped_quad_with_shadow_stays_on_pixel_grid() {
    let Some((device, queue)) = create_device() else {
        return;
    };

    const SOLID_WGSL: &str = concat!(
        include_str!("../src/shader/quad/snap.wgsl"),
        "\n",
        include_str!("../src/shader/color.wgsl"),
        "\n",
        include_str!("../src/shader/quad.wgsl"),
        "\n",
        include_str!("../src/shader/vertex.wgsl"),
        "\n",
        include_str!("../src/shader/quad/shadow.wgsl"),
        "\n",
        include_str!("../src/shader/quad/solid.wgsl"),
    );

    let solid = SolidInstance {
        color: [1.0, 0.0, 0.0, 1.0],
        pos: [16.0, 16.0],
        size: [80.0, 60.0],
        border_color: [0.0; 4],
        border_radius: [0.0; 4],
        border_width: 0.0,
        shadow_color: [0.0, 0.0, 1.0, 0.8],
        shadow_offset: [1.0, 1.0],
        shadow_blur_radius: 2.0,
        snap: 1,
    };
    let solid_attrs = wgpu::vertex_attr_array!(
        0 => Float32x4,
        1 => Float32x2,
        2 => Float32x2,
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32,
        6 => Float32x4,
        7 => Float32x2,
        8 => Float32,
        9 => Uint32,
    );
    let (bpr, data) = render_and_readback(
        &device,
        &queue,
        SOLID_WGSL,
        "solid_vs_main",
        "solid_fs_main",
        bytemuck::bytes_of(&solid),
        size_of::<SolidInstance>() as u64,
        &solid_attrs,
    );
    assert_snapped_edges(bpr, &data, "solid");

    const GRADIENT_WGSL: &str = concat!(
        include_str!("../src/shader/quad/snap.wgsl"),
        "\n",
        include_str!("../src/shader/quad.wgsl"),
        "\n",
        include_str!("../src/shader/vertex.wgsl"),
        "\n",
        include_str!("../src/shader/quad/shadow.wgsl"),
        "\n",
        include_str!("../src/shader/quad/gradient.wgsl"),
        "\n",
        include_str!("../src/shader/color.wgsl"),
        "\n",
        include_str!("../src/shader/color/linear_rgb.wgsl"),
    );

    let red = [
        pack_f16_pair(F16_ONE, F16_ZERO),
        pack_f16_pair(F16_ZERO, F16_ONE),
    ];
    let gradient = GradientInstance {
        colors_1: [red[0], red[1], red[0], red[1]],
        colors_2: [0; 4],
        colors_3: [0; 4],
        colors_4: [0; 4],
        offsets: [
            pack_f16_pair(F16_ZERO, F16_ONE),
            pack_f16_pair(F16_TWO, F16_TWO),
            pack_f16_pair(F16_TWO, F16_TWO),
            pack_f16_pair(F16_TWO, F16_TWO),
        ],
        direction: [16.0, 16.0, 96.0, 16.0],
        pos: [16.0, 16.0],
        size: [80.0, 60.0],
        border_color: [0.0; 4],
        border_radius: [0.0; 4],
        border_width: 0.0,
        shadow_color: [0.0, 0.0, 1.0, 0.8],
        shadow_offset: [1.0, 1.0],
        shadow_blur_radius: 2.0,
        snap: 1,
    };
    let gradient_attrs = wgpu::vertex_attr_array!(
        0 => Uint32x4,
        1 => Uint32x4,
        2 => Uint32x4,
        3 => Uint32x4,
        4 => Uint32x4,
        5 => Float32x4,
        6 => Float32x2,
        7 => Float32x2,
        8 => Float32x4,
        9 => Float32x4,
        10 => Float32,
        11 => Float32x4,
        12 => Float32x2,
        13 => Float32,
        14 => Uint32,
    );
    let (bpr, data) = render_and_readback(
        &device,
        &queue,
        GRADIENT_WGSL,
        "gradient_vs_main",
        "gradient_fs_main",
        bytemuck::bytes_of(&gradient),
        size_of::<GradientInstance>() as u64,
        &gradient_attrs,
    );
    assert_snapped_edges(bpr, &data, "gradient");
}
