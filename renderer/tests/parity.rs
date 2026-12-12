#![allow(missing_docs)]

use iced_renderer::core;
use iced_renderer::core::border;
use iced_renderer::core::renderer::{Headless, Quad};
use iced_renderer::core::{
    Backend, Background, Border, Color, Point, Rectangle, Shadow, Size, Vector,
};

use futures::executor::block_on;

const LOGICAL: f32 = 100.0;
const SCALES: [f32; 6] = [1.0, 1.25, 1.33, 1.5, 1.67, 2.0];
const THRESHOLD: u8 = 64;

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

fn quad(bounds: Rectangle) -> Quad {
    Quad {
        bounds,
        ..Default::default()
    }
}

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
                pixels: 88,
                deviation: 22_476,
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
                pixels: 160,
                deviation: 65_698,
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
                pixels: 106,
                deviation: 142_582,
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
                pixels: 345,
                deviation: 157_262,
            },
        },
    ]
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

    for scene in scenes() {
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

            pixels += different;
            scene_deviation += deviated;
        }

        let scales = SCALES.len();
        let budget_pixels = scene.budget.pixels * scales as u32;
        let budget_deviation = scene.budget.deviation * scales as u64;

        assert!(
            pixels <= budget_pixels,
            "{}: {pixels} differing pixels over {SCALES:?}, budget {budget_pixels}",
            scene.name
        );

        assert!(
            scene_deviation <= budget_deviation,
            "{}: deviation {scene_deviation} over {SCALES:?}, budget {budget_deviation}",
            scene.name
        );

        total_pixels += pixels;
        total_deviation += scene_deviation;
    }

    println!("total differing pixels: {total_pixels}, total deviation: {total_deviation}");
}
