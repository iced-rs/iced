#![allow(missing_docs)]

use iced_graphics::Viewport;
use iced_graphics::core::Renderer as _;
use iced_graphics::core::renderer::{Quad, Scale, Settings};
use iced_graphics::core::{Background, Color, Rectangle, Size};
use iced_vello_cpu::{Renderer, Swapchain};

const BACKGROUND: Color = Color::from_rgb(0.1, 0.1, 0.1);
const TRANSLUCENT: Color = Color::from_rgba(0.1, 0.1, 0.1, 0.5);
const RED: Color = Color::from_rgb(1.0, 0.0, 0.0);
const BLUE: Color = Color::from_rgb(0.0, 0.0, 1.0);

fn draw_quad(renderer: &mut Renderer, x: f32, y: f32, width: f32, height: f32, color: Color) {
    renderer.fill_quad(
        Quad {
            bounds: Rectangle {
                x,
                y,
                width,
                height,
            },
            ..Default::default()
        },
        Background::Color(color),
    );
}

fn incremental(
    scale: f32,
    background: Color,
    previous: impl Fn(&mut Renderer),
    current: impl Fn(&mut Renderer),
) {
    let physical = (100.0 * scale) as u32;
    let viewport = Viewport::with_physical_size(
        Size::new(physical, physical),
        Scale {
            window: 1.0,
            application: scale,
        },
    );
    let size = (physical * physical) as usize * 4;

    let mut swapchain = Swapchain::new();
    swapchain.configure(physical as u16, physical as u16);

    let mut previous_renderer = Renderer::new(Settings::default());
    previous(&mut previous_renderer);
    let mut incremental = vec![0; size];
    let _ = swapchain.render(
        0,
        &viewport,
        background,
        &mut previous_renderer,
        &mut incremental,
    );

    let mut current_renderer = Renderer::new(Settings::default());
    current(&mut current_renderer);
    let _ = swapchain.render(
        1,
        &viewport,
        background,
        &mut current_renderer,
        &mut incremental,
    );

    let mut full_swapchain = Swapchain::new();
    full_swapchain.configure(physical as u16, physical as u16);
    let mut full_renderer = Renderer::new(Settings::default());
    current(&mut full_renderer);
    let mut full = vec![0; size];
    let _ = full_swapchain.render(0, &viewport, background, &mut full_renderer, &mut full);

    if incremental != full {
        let differing = incremental
            .iter()
            .zip(&full)
            .filter(|(a, b)| a != b)
            .count();
        let first = incremental
            .iter()
            .zip(&full)
            .position(|(a, b)| a != b)
            .expect("buffers differ");
        panic!(
            "incremental render diverged from a full render: {differing} differing bytes, first differing pixel at index {}",
            first / 4
        );
    }
}

#[test]
fn moving_quad() {
    for scale in [1.0, 2.0] {
        incremental(
            scale,
            BACKGROUND,
            |r| draw_quad(r, 10.0, 10.0, 30.0, 30.0, RED),
            |r| draw_quad(r, 30.0, 30.0, 30.0, 30.0, RED),
        );
    }
}

#[test]
fn appearing_quad() {
    incremental(
        1.0,
        BACKGROUND,
        |_| {},
        |r| draw_quad(r, 20.0, 20.0, 40.0, 40.0, RED),
    );
}

#[test]
fn resizing_quad() {
    incremental(
        1.0,
        BACKGROUND,
        |r| draw_quad(r, 20.0, 20.0, 30.0, 30.0, RED),
        |r| draw_quad(r, 20.0, 20.0, 50.0, 50.0, RED),
    );
}

#[test]
fn recolored_quad() {
    incremental(
        1.0,
        BACKGROUND,
        |r| draw_quad(r, 20.0, 20.0, 30.0, 30.0, RED),
        |r| draw_quad(r, 20.0, 20.0, 30.0, 30.0, BLUE),
    );
}

#[test]
fn translucent_background() {
    incremental(
        1.0,
        TRANSLUCENT,
        |r| draw_quad(r, 10.0, 10.0, 30.0, 30.0, RED),
        |r| draw_quad(r, 30.0, 30.0, 30.0, 30.0, RED),
    );
}
