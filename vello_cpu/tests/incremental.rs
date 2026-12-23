#![allow(missing_docs)]

use iced_graphics::Viewport;
use iced_graphics::core::Renderer as _;
use iced_graphics::core::alignment;
use iced_graphics::core::renderer::{Quad, Scale, Settings};
use iced_graphics::core::text::Alignment;
use iced_graphics::core::{
    Background, Color, Rectangle, Shadow, Size, Text, Transformation, Vector,
};
use iced_vello_cpu::{Renderer, Swapchain};
use std::path::{Path, PathBuf};

const BACKGROUND: Color = Color::from_rgb(0.1, 0.1, 0.1);
const TRANSLUCENT: Color = Color::from_rgba(0.1, 0.1, 0.1, 0.5);
const RED: Color = Color::from_rgb(1.0, 0.0, 0.0);
const BLUE: Color = Color::from_rgb(0.0, 0.0, 1.0);
const LAYER: Rectangle = Rectangle {
    x: 0.0,
    y: 0.0,
    width: 100.0,
    height: 100.0,
};
const GAP: u32 = 8;
const THRESHOLD: u8 = 64;
const AMPLIFY: u32 = 8;

#[test]
fn moving_quad() {
    for scale in [1.0, 2.0] {
        incremental(
            "moving_quad",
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
        "appearing_quad",
        1.0,
        BACKGROUND,
        |_| {},
        |r| draw_quad(r, 20.0, 20.0, 40.0, 40.0, RED),
    );
}

#[test]
fn resizing_quad() {
    incremental(
        "resizing_quad",
        1.0,
        BACKGROUND,
        |r| draw_quad(r, 20.0, 20.0, 30.0, 30.0, RED),
        |r| draw_quad(r, 20.0, 20.0, 50.0, 50.0, RED),
    );
}

#[test]
fn recolored_quad() {
    incremental(
        "recolored_quad",
        1.0,
        BACKGROUND,
        |r| draw_quad(r, 20.0, 20.0, 30.0, 30.0, RED),
        |r| draw_quad(r, 20.0, 20.0, 30.0, 30.0, BLUE),
    );
}

#[test]
fn translucent_background() {
    incremental(
        "translucent_background",
        1.0,
        TRANSLUCENT,
        |r| draw_quad(r, 10.0, 10.0, 30.0, 30.0, RED),
        |r| draw_quad(r, 30.0, 30.0, 30.0, 30.0, RED),
    );
}

#[test]
fn thin_geometry_damage_is_not_dropped() {
    incremental(
        "thin_geometry_damage_is_not_dropped",
        2.0,
        BACKGROUND,
        |r| draw_thin_bar(r, RED),
        |r| draw_thin_bar(r, BLUE),
    );
}

#[test]
fn wide_stroke_damage_covers_ink() {
    incremental(
        "wide_stroke_damage_covers_ink",
        1.0,
        BACKGROUND,
        |r| draw_stroke(r, RED),
        |r| draw_stroke(r, BLUE),
    );
}

#[test]
fn shadow_outside_layer_is_repainted() {
    for scale in [1.0, 2.0] {
        incremental(
            "shadow_outside_layer_is_repainted",
            scale,
            BACKGROUND,
            |r| {
                draw_layered_quad(
                    r,
                    Rectangle {
                        x: 10.0,
                        y: 10.0,
                        width: 30.0,
                        height: 30.0,
                    },
                    Shadow::default(),
                    RED,
                );
            },
            |r| {
                draw_layered_quad(
                    r,
                    Rectangle {
                        x: 110.0,
                        y: 35.0,
                        width: 30.0,
                        height: 30.0,
                    },
                    Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.75),
                        offset: Vector::new(-40.0, 0.0),
                        blur_radius: 20.0,
                    },
                    RED,
                );
            },
        );
    }
}

#[test]
fn aligned_cached_text_is_repainted() {
    for (name, align_x, align_y) in [
        (
            "centered_cached_text",
            Alignment::Default,
            alignment::Vertical::Center,
        ),
        (
            "bottom_aligned_cached_text",
            Alignment::Default,
            alignment::Vertical::Bottom,
        ),
        (
            "horizontally_centered_cached_text",
            Alignment::Center,
            alignment::Vertical::Top,
        ),
        (
            "right_aligned_cached_text",
            Alignment::Right,
            alignment::Vertical::Top,
        ),
    ] {
        incremental(
            name,
            1.0,
            BACKGROUND,
            |r| draw_empty_layer(r),
            |r| {
                draw_cached_text(
                    r,
                    cached_text(
                        "Hello World",
                        Size::new(60.0, 20.0),
                        16.0,
                        20.0,
                        align_x,
                        align_y,
                    ),
                )
            },
        );
    }
}

#[test]
fn glyph_ink_past_the_box_is_repainted() {
    incremental_text(
        "glyph_ink_past_the_box_is_repainted",
        "gjpq",
        40.0,
        28.0,
        78.0,
        alignment::Vertical::Top,
    );
}

#[test]
fn tight_line_height_glyph_ink_is_repainted() {
    incremental_text(
        "tight_line_height_glyph_ink_is_repainted",
        "gjpq",
        40.0,
        16.0,
        78.0,
        alignment::Vertical::Top,
    );
}

#[test]
fn centered_tight_line_height_glyph_ink_is_repainted() {
    incremental_text(
        "centered_tight_line_height_glyph_ink_is_repainted",
        "gjpq",
        40.0,
        16.0,
        78.0,
        alignment::Vertical::Center,
    );
}

#[test]
fn wrapped_tight_line_height_glyph_ink_is_repainted() {
    incremental_text(
        "wrapped_tight_line_height_glyph_ink_is_repainted",
        "Hello World",
        32.0,
        16.0,
        40.0,
        alignment::Vertical::Top,
    );
}

#[test]
fn loose_line_height_glyph_ink_is_repainted() {
    incremental_text(
        "loose_line_height_glyph_ink_is_repainted",
        "Hello World",
        16.0,
        32.0,
        60.0,
        alignment::Vertical::Top,
    );
}

#[test]
fn moved_text_group_is_repainted() {
    incremental(
        "moved_text_group_is_repainted",
        1.0,
        BACKGROUND,
        |r| draw_text_group(r, Transformation::IDENTITY),
        |r| draw_text_group(r, Transformation::translate(30.0, 20.0)),
    );
}

#[test]
fn rotated_image_reaches_past_its_bounds() {
    incremental(
        "rotated_image_reaches_past_its_bounds",
        1.0,
        BACKGROUND,
        |_| {},
        |r| draw_rotated_image(r),
    );
}

fn incremental_text(
    name: &str,
    content: &str,
    size: f32,
    line_height: f32,
    box_width: f32,
    align_y: alignment::Vertical,
) {
    incremental(
        name,
        1.0,
        BACKGROUND,
        |r| draw_empty_layer(r),
        |r| {
            draw_cached_text(
                r,
                cached_text(
                    content,
                    Size::new(box_width, line_height),
                    size,
                    line_height,
                    Alignment::Default,
                    align_y,
                ),
            )
        },
    );
}
fn incremental(
    name: &str,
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
        let composed = compose(&full, &incremental, physical);
        let path = write_shot(name, scale, &composed, physical);
        panic!(
            "incremental render diverged from a full render: {differing} differing bytes, first differing pixel at index {}, side by side in {}",
            first / 4,
            path.display()
        );
    }
}

fn put(out: &mut [u8], width: u32, y: u32, column: u32, rgb: [u8; 3]) {
    let offset = ((y * width + column) as usize) * 3;
    out[offset..offset + 3].copy_from_slice(&rgb);
}

fn rgb(pixel: &[u8], index: usize) -> [u8; 3] {
    [pixel[index + 2], pixel[index + 1], pixel[index]]
}

fn compose(reference: &[u8], candidate: &[u8], side: u32) -> Vec<u8> {
    let width = side * 3 + GAP * 2;
    let mut out = vec![24u8; (width * side) as usize * 3];

    for y in 0..side {
        for x in 0..side {
            let index = ((y * side + x) as usize) * 4;
            let reference_rgb = rgb(reference, index);
            let candidate_rgb = rgb(candidate, index);

            put(&mut out, width, y, x, reference_rgb);
            put(&mut out, width, y, side + GAP + x, candidate_rgb);

            let difference: [u8; 3] = (0..3)
                .map(|channel| {
                    ((u32::from(reference_rgb[channel].abs_diff(candidate_rgb[channel])) * AMPLIFY)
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
                if exceeds { [255, 255, 255] } else { difference },
            );
        }
    }

    out
}

fn shots_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("incremental")
}

fn write_shot(name: &str, scale: f32, composed: &[u8], side: u32) -> PathBuf {
    let dir = shots_dir();
    std::fs::create_dir_all(&dir).expect("create the shots directory");

    let path = dir.join(format!("{}_{}.png", name.replace(' ', "-"), scale));

    image::save_buffer(
        &path,
        composed,
        side * 3 + GAP * 2,
        side,
        image::ColorType::Rgb8,
    )
    .expect("save the shot");

    path
}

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

fn draw_thin_bar(renderer: &mut Renderer, color: Color) {
    use iced_graphics::core::Point;
    use iced_graphics::geometry::Frame;
    use iced_graphics::geometry::Renderer as _;

    let bounds = Rectangle::with_size(Size::new(100.0, 100.0));
    let mut frame = Frame::with_bounds(renderer, bounds);
    frame.fill_rectangle(Point::new(10.0, 50.0), Size::new(50.0, 0.5), color);
    renderer.draw_geometry(frame.into_geometry());
}

fn draw_stroke(renderer: &mut Renderer, color: Color) {
    use iced_graphics::core::Point;
    use iced_graphics::geometry::Frame;
    use iced_graphics::geometry::LineCap;
    use iced_graphics::geometry::Path;
    use iced_graphics::geometry::Renderer as _;
    use iced_graphics::geometry::Stroke;

    let bounds = Rectangle::with_size(Size::new(100.0, 100.0));
    let mut frame = Frame::with_bounds(renderer, bounds);
    let path = Path::line(Point::new(20.0, 50.0), Point::new(80.0, 50.0));
    let stroke = Stroke::default()
        .with_width(12.0)
        .with_line_cap(LineCap::Square)
        .with_color(color);
    frame.stroke(&path, stroke);
    renderer.draw_geometry(frame.into_geometry());
}

fn draw_text_group(renderer: &mut Renderer, transformation: Transformation) {
    use iced_graphics::core::Point;
    use iced_graphics::geometry;
    use iced_graphics::geometry::Renderer as _;

    let mut frame = geometry::Frame::with_bounds(renderer, LAYER);
    frame.fill_text(geometry::Text {
        content: "Hello".to_string(),
        position: Point::new(20.0, 40.0),
        color: Color::WHITE,
        ..Default::default()
    });

    renderer.with_transformation(transformation, |renderer| {
        renderer.draw_geometry(frame.into_geometry())
    });
}

fn draw_rotated_image(renderer: &mut Renderer) {
    use std::f32::consts::FRAC_PI_4;

    use iced_graphics::core::Point;
    use iced_graphics::core::Radians;
    use iced_graphics::core::image::Renderer as _;
    use iced_graphics::geometry;
    use iced_graphics::geometry::Renderer as _;

    let handle = iced_graphics::core::image::Handle::from_rgba(8, 32, vec![255; 8 * 32 * 4]);
    assert!(
        renderer.load_image(&handle).is_ok(),
        "the image did not load"
    );

    let mut image = geometry::Image::new(handle);
    image.rotation = Radians(FRAC_PI_4);

    let mut frame = geometry::Frame::with_bounds(renderer, LAYER);
    frame.draw_image(
        Rectangle::new(Point::new(30.0, 30.0), Size::new(40.0, 40.0)),
        image,
    );

    renderer.draw_geometry(frame.into_geometry());
}

fn draw_layered_quad(renderer: &mut Renderer, bounds: Rectangle, shadow: Shadow, color: Color) {
    renderer.start_layer(LAYER);
    renderer.fill_quad(
        Quad {
            bounds,
            shadow,
            snap: false,
            ..Default::default()
        },
        Background::Color(color),
    );
    renderer.end_layer();
}

fn draw_empty_layer(renderer: &mut Renderer) {
    renderer.start_layer(LAYER);
    renderer.end_layer();
}

fn cached_text(
    content: &str,
    bounds: Size,
    size: f32,
    line_height: f32,
    align_x: Alignment,
    align_y: alignment::Vertical,
) -> Text {
    use iced_graphics::core::text::{Ellipsis, LineHeight, Shaping, Wrapping};
    use iced_graphics::core::{Font, Pixels};

    Text {
        content: content.to_string(),
        bounds,
        size: Pixels(size),
        line_height: LineHeight::Absolute(Pixels(line_height)),
        font: Font::DEFAULT,
        align_x,
        align_y,
        shaping: Shaping::Basic,
        wrapping: Wrapping::default(),
        ellipsis: Ellipsis::default(),
        hint_factor: None,
    }
}

fn draw_cached_text(renderer: &mut Renderer, text: Text) {
    use iced_graphics::core::Point;
    use iced_graphics::core::text::Renderer as _;

    renderer.start_layer(LAYER);
    renderer.fill_text(text, Point::new(20.0, 50.0), Color::WHITE, LAYER);
    renderer.end_layer();
}
