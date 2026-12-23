#![allow(missing_docs)]

use iced_renderer::core;
use iced_renderer::core::border;
use iced_renderer::core::renderer::{Headless, Quad};
use iced_renderer::core::{
    Backend, Background, Border, Color, Point, Rectangle, Shadow, Size, Vector,
};

use futures::executor::block_on;
use std::path::{Path, PathBuf};

const LOGICAL: f32 = 100.0;
const SCALES: [f32; 6] = [1.0, 1.25, 1.33, 1.5, 1.67, 2.0];
const THRESHOLD: u8 = 64;
const AMPLIFY: u32 = 8;
const ROTATED_IMAGE_BUDGET: u32 = 400;
const ROTATION: f32 = 45.0;
const GAP: u32 = 8;

struct Budget {
    pixels: u32,
    deviation: u64,
}

struct Scene {
    name: &'static str,
    quad: Quad,
    background: Background,
    budget: Budget,
}

const BACKGROUND: Color = Color::WHITE;

fn scenes() -> Vec<Scene> {
    let fractional = Rectangle::new(Point::new(10.25, 10.25), Size::new(20.5, 20.5));
    let integral = Rectangle::new(Point::new(10.0, 10.0), Size::new(20.0, 20.0));
    let white = Background::Color(Color::from_rgb(1.0, 1.0, 1.0));

    vec![
        Scene {
            name: "snapped fractional",
            quad: Quad {
                snap: true,
                ..quad(fractional)
            },
            background: Background::Color(Color::from_rgb(1.0, 0.0, 0.0)),
            budget: Budget {
                pixels: 0,
                deviation: 0,
            },
        },
        Scene {
            name: "unsnapped fractional",
            quad: quad(fractional),
            background: Background::Color(Color::from_rgb(1.0, 0.0, 0.0)),
            budget: Budget {
                pixels: 0,
                deviation: 948,
            },
        },
        Scene {
            name: "snapped integral",
            quad: Quad {
                snap: true,
                ..quad(integral)
            },
            background: Background::Color(Color::from_rgb(0.0, 1.0, 0.0)),
            budget: Budget {
                pixels: 0,
                deviation: 0,
            },
        },
        Scene {
            name: "border",
            quad: Quad {
                border: Border {
                    color: Color::from_rgb(0.0, 0.0, 1.0),
                    width: 3.0,
                    radius: border::Radius::from(4.0),
                },
                ..quad(fractional)
            },
            background: white,
            budget: Budget {
                pixels: 0,
                deviation: 5_281,
            },
        },
        Scene {
            name: "translucent border",
            quad: Quad {
                border: Border {
                    color: Color::from_rgba(0.0, 0.0, 1.0, 0.5),
                    width: 4.0,
                    radius: border::Radius::from(6.0),
                },
                ..quad(fractional)
            },
            background: Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.5)),
            budget: Budget {
                pixels: 0,
                deviation: 6_124,
            },
        },
        Scene {
            name: "shadow",
            quad: Quad {
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
                    offset: Vector::new(4.0, 4.0),
                    blur_radius: 6.0,
                },
                ..quad(fractional)
            },
            background: white,
            budget: Budget {
                pixels: 0,
                deviation: 7_391,
            },
        },
        Scene {
            name: "rounded shadow",
            quad: Quad {
                border: Border {
                    radius: border::Radius::from(5.0),
                    ..Default::default()
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
                    offset: Vector::new(4.0, 4.0),
                    blur_radius: 6.0,
                },
                ..quad(fractional)
            },
            background: white,
            budget: Budget {
                pixels: 0,
                deviation: 2_654,
            },
        },
    ]
}

#[test]
fn quad_parity() {
    let settings = core::renderer::Settings::default();

    let mut cpu = block_on(<iced_vello_cpu::Renderer as Headless>::new(
        settings,
        &Backend::from("vello-cpu"),
    ))
    .expect("vello-cpu renderer");

    let Some(mut gpu) = block_on(<iced_wgpu::Renderer as Headless>::new(
        settings,
        &Backend::from("wgpu"),
    )) else {
        eprintln!("skipping: no wgpu adapter");
        return;
    };

    let mut total_pixels = 0;
    let mut total_deviation = 0;
    let mut failures = Vec::new();

    for scene in scenes() {
        let mut shots = Vec::new();
        let mut pixels = 0;
        let mut scene_deviation = 0;

        for scale in SCALES {
            let cpu_shot = render(&mut cpu, &scene, scale);
            let gpu_shot = render(&mut gpu, &scene, scale);

            let side = physical(scale).width * physical(scale).height;
            let different = differing(&cpu_shot, &gpu_shot) as u32;
            let deviated = deviation(&cpu_shot, &gpu_shot);

            println!(
                "{} at {scale}x: {different}/{side} pixels differ, deviation {deviated}",
                scene.name
            );

            shots.push((scale, cpu_shot, gpu_shot));
            pixels += different;
            scene_deviation += deviated;
        }

        let scales = SCALES.len();
        let budget_pixels = scene.budget.pixels * scales as u32;
        let budget_deviation = scene.budget.deviation * scales as u64;

        if pixels > budget_pixels || scene_deviation > budget_deviation {
            let dir = write_shots(scene.name, &shots);

            failures.push(format!(
                "{}: {pixels} differing pixels (budget {budget_pixels}), deviation {scene_deviation} (budget {budget_deviation}), side by sides in {}",
                scene.name, dir.display()
            ));
        }

        total_pixels += pixels;
        total_deviation += scene_deviation;
    }

    println!("total differing pixels: {total_pixels}, total deviation: {total_deviation}");

    assert!(
        failures.is_empty(),
        "parity budgets exceeded:\n{}",
        failures.join("\n")
    );
}

#[test]
fn rotated_image_parity() {
    use iced_renderer::core::image::Renderer as _;

    let settings = core::renderer::Settings::default();

    let mut cpu = block_on(<iced_vello_cpu::Renderer as Headless>::new(
        settings,
        &Backend::from("vello-cpu"),
    ))
    .expect("vello-cpu renderer");

    let Some(mut gpu) = block_on(<iced_wgpu::Renderer as Headless>::new(
        settings,
        &Backend::from("wgpu"),
    )) else {
        eprintln!("skipping: no wgpu adapter");
        return;
    };

    let handle = core::image::Handle::from_rgba(32, 16, vec![[255, 0, 0, 255]; 32 * 16].concat());
    assert!(cpu.load_image(&handle).is_ok(), "load on vello-cpu");
    assert!(gpu.load_image(&handle).is_ok(), "load on wgpu");

    let bounds = Rectangle::new(Point::new(20.0, 30.0), Size::new(80.0, 20.0));
    let clip_bounds = Rectangle::with_size(Size::new(LOGICAL, LOGICAL));

    let mut shots = Vec::new();
    let mut pixels = 0;

    for scale in SCALES {
        let cpu_shot = draw_rotated_image(&mut cpu, &handle, bounds, clip_bounds, ROTATION, scale);
        let gpu_shot = draw_rotated_image(&mut gpu, &handle, bounds, clip_bounds, ROTATION, scale);

        let different = differing(&cpu_shot, &gpu_shot) as u32;
        let side = physical(scale).width * physical(scale).height;

        println!("rotated image at {scale}x: {different}/{side} pixels differ");

        pixels += different;
        shots.push((scale, cpu_shot, gpu_shot));
    }

    let dir = write_shots("rotated-image", &shots);
    let budget = ROTATED_IMAGE_BUDGET * SCALES.len() as u32;

    assert!(
        pixels <= budget,
        "the renderers differ on a rotated image: {pixels} differing pixels (budget {budget}), side by sides in {}",
        dir.display()
    );
}

fn quad(bounds: Rectangle) -> Quad {
    Quad {
        bounds,
        snap: false,
        ..Default::default()
    }
}

fn physical(scale: f32) -> Size<u32> {
    let side = (LOGICAL * scale) as u32;

    Size::new(side, side)
}

fn render<R>(renderer: &mut R, scene: &Scene, scale: f32) -> Vec<u8>
where
    R: Headless + core::Renderer,
{
    renderer.reset(Rectangle::with_size(Size::new(LOGICAL, LOGICAL)));
    renderer.fill_quad(scene.quad, scene.background);

    renderer.screenshot(physical(scale), scale, BACKGROUND)
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(x, y)| (0..4).any(|i| x[i].abs_diff(y[i]) > THRESHOLD))
        .count()
}

fn deviation(a: &[u8], b: &[u8]) -> u64 {
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .map(|(x, y)| (0..4).map(|i| x[i].abs_diff(y[i]) as u64).sum::<u64>())
        .sum()
}

fn put(out: &mut [u8], width: u32, y: u32, column: u32, rgb: [u8; 3]) {
    let offset = ((y * width + column) as usize) * 3;

    out[offset..offset + 3].copy_from_slice(&rgb);
}

fn compose(reference: &[u8], candidate: &[u8], side: u32) -> Vec<u8> {
    let width = side * 3 + GAP * 2;
    let mut out = vec![24u8; (width * side) as usize * 3];

    for y in 0..side {
        for x in 0..side {
            let index = ((y * side + x) as usize) * 4;

            put(
                &mut out,
                width,
                y,
                x,
                [reference[index], reference[index + 1], reference[index + 2]],
            );
            put(
                &mut out,
                width,
                y,
                side + GAP + x,
                [candidate[index], candidate[index + 1], candidate[index + 2]],
            );

            let difference: [u8; 3] = (0..3)
                .map(|channel| {
                    ((u32::from(reference[index + channel].abs_diff(candidate[index + channel]))
                        * AMPLIFY)
                        .min(255)) as u8
                })
                .collect::<Vec<u8>>()
                .try_into()
                .unwrap();

            let exceeds = (0..4).any(|channel| {
                reference[index + channel].abs_diff(candidate[index + channel]) > THRESHOLD
            });

            put(
                &mut out,
                width,
                y,
                side * 2 + GAP * 2 + x,
                if exceeds { [255, 0, 0] } else { difference },
            );
        }
    }

    out
}

fn shots_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("parity")
}

fn write_shots(name: &str, shots: &[(f32, Vec<u8>, Vec<u8>)]) -> PathBuf {
    let dir = shots_dir();

    std::fs::create_dir_all(&dir).expect("create the shots directory");

    let mut paths = Vec::new();

    for (scale, cpu, gpu) in shots {
        let side = physical(*scale).width;
        let composed = compose(gpu, cpu, side);
        let path = dir.join(format!("{}_{}.png", name.replace(' ', "-"), scale));

        image::save_buffer(
            &path,
            &composed,
            side * 3 + GAP * 2,
            side,
            image::ColorType::Rgb8,
        )
        .expect("save the shot");

        paths.push(path);
    }

    dir
}

fn draw_rotated_image<R>(
    renderer: &mut R,
    handle: &core::image::Handle,
    bounds: Rectangle,
    clip_bounds: Rectangle,
    degrees: f32,
    scale: f32,
) -> Vec<u8>
where
    R: Headless + core::Renderer + core::image::Renderer<Handle = core::image::Handle>,
{
    renderer.reset(Rectangle::with_size(Size::new(LOGICAL, LOGICAL)));

    let mut image = core::image::Image::new(handle.clone());
    image.rotation = core::Radians(degrees.to_radians());

    renderer.draw_image(image, bounds, clip_bounds);

    renderer.screenshot(physical(scale), scale, BACKGROUND)
}
