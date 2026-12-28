//! Tests for the `progress_bar` widget.
use iced_renderer::Renderer as HeadlessRenderer;
use iced_widget::core::border::{self, Border};
use iced_widget::core::layout;
use iced_widget::core::mouse;
use iced_widget::core::renderer::{self, Headless};
use iced_widget::core::widget::Tree;
use iced_widget::core::{
    Background, Color, Font, Layout, Never, Point, Rectangle, Size, Transformation, Widget,
};
use iced_widget::{Theme, progress_bar};

#[derive(Debug, Clone, PartialEq)]
enum DrawOp {
    StartLayer(Rectangle),
    EndLayer,
    FillQuad {
        quad: renderer::Quad,
        background: Background,
    },
}

#[derive(Default)]
struct RecordingRenderer {
    ops: Vec<DrawOp>,
}

impl renderer::Renderer for RecordingRenderer {
    fn start_layer(&mut self, bounds: Rectangle) {
        self.ops.push(DrawOp::StartLayer(bounds));
    }

    fn end_layer(&mut self) {
        self.ops.push(DrawOp::EndLayer);
    }

    fn start_transformation(&mut self, _transformation: Transformation) {}

    fn end_transformation(&mut self) {}

    fn fill_quad(&mut self, quad: renderer::Quad, background: impl Into<Background>) {
        self.ops.push(DrawOp::FillQuad {
            quad,
            background: background.into(),
        });
    }

    fn allocate_image(
        &self,
        _handle: &iced_widget::core::image::Handle,
        _callback: impl FnOnce(
            Result<iced_widget::core::image::Allocation, iced_widget::core::image::Error>,
        ) + Send
        + 'static,
    ) {
    }

    fn hint(&mut self, _scale: renderer::Scale) {}

    fn scale(&self) -> Option<renderer::Scale> {
        None
    }

    fn reset(&mut self, _new_bounds: Rectangle) {
        self.ops.clear();
    }

    fn settings(&self) -> renderer::Settings {
        renderer::Settings {
            font: Font::DEFAULT,
            ..renderer::Settings::default()
        }
    }
}

fn draw_with_recorder(
    widget: &mut impl Widget<Never, Theme, RecordingRenderer>,
    viewport: Size,
) -> Vec<DrawOp> {
    let mut renderer = RecordingRenderer::default();
    let mut tree = Tree::new(&*widget);
    let limits = layout::Limits::new(Size::ZERO, viewport);
    widget.layout(&mut tree, &renderer, &limits);

    let layout = Layout::new(tree.size);
    let theme = Theme::Dark;

    widget.draw(
        &tree,
        &mut renderer,
        &theme,
        &renderer::Style::default(),
        layout,
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(viewport),
    );

    renderer.ops
}

fn render_rgba(
    widget: &mut impl Widget<Never, Theme, HeadlessRenderer>,
    size: Size<u32>,
    canvas_color: Color,
) -> Vec<u8> {
    let mut renderer = HeadlessRenderer::new(renderer::Settings::default());

    let logical_size = Size::new(size.width as f32, size.height as f32);
    let mut tree = Tree::new(&*widget);
    let limits = layout::Limits::new(Size::ZERO, logical_size);
    widget.layout(&mut tree, &renderer, &limits);

    let layout = Layout::new(tree.size);
    let theme = Theme::Dark;

    widget.draw(
        &tree,
        &mut renderer,
        &theme,
        &renderer::Style::default(),
        layout,
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(logical_size),
    );

    renderer.screenshot(size, 1.0, canvas_color)
}

#[test]
fn horizontal_rounded_clips_fill_to_progress_bounds() {
    let bg_color = Color::from_rgb(0.0, 0.0, 1.0);
    let bar_color = Color::from_rgb(1.0, 0.0, 0.0);
    let border_color = Color::from_rgb(0.0, 1.0, 0.0);

    let mut bar = progress_bar(0.0..=100.0, 2.0)
        .length(200)
        .girth(30)
        .style(move |_| progress_bar::Style {
            background: bg_color.into(),
            bar: bar_color.into(),
            border: Border {
                color: border_color,
                width: 2.0,
                radius: border::radius(15),
            },
        });

    let ops = draw_with_recorder(&mut bar, Size::new(200.0, 30.0));

    assert_eq!(ops.len(), 4);

    let full_bounds = Rectangle::new(Point::ORIGIN, Size::new(200.0, 30.0));
    let expected_fill_bounds = Rectangle::new(Point::ORIGIN, Size::new(4.0, 30.0));

    match &ops[0] {
        DrawOp::FillQuad { quad, background } => {
            assert_eq!(quad.bounds, full_bounds);
            assert_eq!(quad.border.color, border_color);
            assert_eq!(quad.border.width, 2.0);
            assert_eq!(quad.border.radius, border::radius(15));
            assert_eq!(*background, Background::Color(bg_color));
        }
        other => panic!("expected background FillQuad, got {other:?}"),
    }

    assert_eq!(ops[1], DrawOp::StartLayer(expected_fill_bounds));

    match &ops[2] {
        DrawOp::FillQuad { quad, background } => {
            assert_eq!(quad.bounds, full_bounds);
            assert_eq!(quad.border.color, Color::TRANSPARENT);
            assert_eq!(quad.border.width, 2.0);
            assert_eq!(quad.border.radius, border::radius(15));
            assert_eq!(*background, Background::Color(bar_color));
        }
        other => panic!("expected bar FillQuad, got {other:?}"),
    }

    assert_eq!(ops[3], DrawOp::EndLayer);
}

#[test]
fn vertical_rounded_clips_fill_to_progress_bounds() {
    let bg_color = Color::from_rgb(0.0, 0.0, 1.0);
    let bar_color = Color::from_rgb(1.0, 0.0, 0.0);

    let mut bar = progress_bar(0.0..=100.0, 2.0)
        .length(200)
        .girth(30)
        .vertical(true)
        .style(move |_| progress_bar::Style {
            background: bg_color.into(),
            bar: bar_color.into(),
            border: border::rounded(15),
        });

    let ops = draw_with_recorder(&mut bar, Size::new(30.0, 200.0));

    assert_eq!(ops.len(), 4);

    let full_bounds = Rectangle::new(Point::ORIGIN, Size::new(30.0, 200.0));
    let expected_fill_bounds = Rectangle::new(Point::new(0.0, 196.0), Size::new(30.0, 4.0));

    assert_eq!(ops[1], DrawOp::StartLayer(expected_fill_bounds));

    match &ops[2] {
        DrawOp::FillQuad { quad, background } => {
            assert_eq!(quad.bounds, full_bounds);
            assert_eq!(quad.border.color, Color::TRANSPARENT);
            assert_eq!(quad.border.radius, border::radius(15));
            assert_eq!(*background, Background::Color(bar_color));
        }
        other => panic!("expected bar FillQuad, got {other:?}"),
    }

    assert_eq!(ops[3], DrawOp::EndLayer);
}

#[test]
fn zero_and_empty_range_skip_fill_layer() {
    for (range, value) in [(0.0..=100.0, 0.0), (50.0..=50.0, 50.0)] {
        let mut bar = progress_bar(range, value).length(200).girth(30);
        let ops = draw_with_recorder(&mut bar, Size::new(200.0, 30.0));

        assert_eq!(ops.len(), 1);
        assert!(matches!(ops[0], DrawOp::FillQuad { .. }));
    }
}

fn is_outside_rounded_rect(
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    radius: f32,
    margin: f32,
) -> bool {
    let x0 = x as f32;
    let y0 = y as f32;
    let x1 = x0 + 1.0;
    let y1 = y0 + 1.0;
    let w = width as f32;
    let h = height as f32;

    let (cx, cy, px, py) = if x1 <= radius && y1 <= radius {
        (radius, radius, x1, y1)
    } else if x0 >= w - radius && y1 <= radius {
        (w - radius, radius, x0, y1)
    } else if x1 <= radius && y0 >= h - radius {
        (radius, h - radius, x1, y0)
    } else if x0 >= w - radius && y0 >= h - radius {
        (w - radius, h - radius, x0, y0)
    } else {
        return false;
    };

    let dx = px - cx;
    let dy = py - cy;
    (dx * dx + dy * dy).sqrt() > radius + margin
}

fn is_inside_rounded_rect(
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    radius: f32,
    margin: f32,
) -> bool {
    let x0 = x as f32;
    let y0 = y as f32;
    let x1 = x0 + 1.0;
    let y1 = y0 + 1.0;
    let w = width as f32;
    let h = height as f32;

    let (cx, cy, px, py) = if x0 < radius && y0 < radius {
        (radius, radius, x0, y0)
    } else if x1 > w - radius && y0 < radius {
        (w - radius, radius, x1, y0)
    } else if x0 < radius && y1 > h - radius {
        (radius, h - radius, x0, y1)
    } else if x1 > w - radius && y1 > h - radius {
        (w - radius, h - radius, x1, y1)
    } else {
        return x0 >= margin && y0 >= margin && x1 <= w - margin && y1 <= h - margin;
    };

    let dx = px - cx;
    let dy = py - cy;
    (dx * dx + dy * dy).sqrt() < radius - margin
}

#[test]
fn horizontal_rounded_low_value_does_not_overflow_pixels() {
    let bg_color = Color::from_rgb(0.0, 0.0, 1.0);
    let bar_color = Color::from_rgb(1.0, 0.0, 0.0);

    // 200x30 pill-shaped bar with radius 15 and 5% progress (10px fill < 2 * radius).
    let mut bar = progress_bar(0.0..=100.0, 5.0)
        .length(200)
        .girth(30)
        .style(move |_| progress_bar::Style {
            background: bg_color.into(),
            bar: bar_color.into(),
            border: border::rounded(15),
        });

    let width = 200u32;
    let height = 30u32;
    let radius = 15.0;
    let fill_width = 10u32;
    let rgba = render_rgba(&mut bar, Size::new(width, height), Color::WHITE);

    let mut checked_outside = 0usize;
    let mut checked_inside_fill = 0usize;

    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            let [r, g, b, _a] = [rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3]];

            if is_outside_rounded_rect(x, y, width, height, radius, 0.5) {
                checked_outside += 1;
                assert!(
                    r == g && g == b && r >= 254,
                    "pixel ({x}, {y}) overflowed outside rounded background: rgba=({r}, {g}, {b})"
                );
            } else if x + 1 <= fill_width
                && is_inside_rounded_rect(x, y, width, height, radius, 0.5)
            {
                checked_inside_fill += 1;
                assert!(
                    r > 200 && g < 50 && b < 50,
                    "expected red fill at interior pixel ({x}, {y}), got rgba=({r}, {g}, {b})"
                );
            }
        }
    }

    assert!(checked_outside > 0);
    assert!(checked_inside_fill > 0);
}

#[test]
fn vertical_rounded_low_value_does_not_overflow_pixels() {
    let bg_color = Color::from_rgb(0.0, 0.0, 1.0);
    let bar_color = Color::from_rgb(1.0, 0.0, 0.0);

    // 30x200 pill-shaped vertical bar with radius 15 and 5% progress (10px fill < 2 * radius).
    let mut bar = progress_bar(0.0..=100.0, 5.0)
        .length(200)
        .girth(30)
        .vertical(true)
        .style(move |_| progress_bar::Style {
            background: bg_color.into(),
            bar: bar_color.into(),
            border: border::rounded(15),
        });

    let width = 30u32;
    let height = 200u32;
    let radius = 15.0;
    let fill_top = 190u32;
    let rgba = render_rgba(&mut bar, Size::new(width, height), Color::WHITE);

    let mut checked_outside = 0usize;
    let mut checked_inside_fill = 0usize;

    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            let [r, g, b, _a] = [rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3]];

            if is_outside_rounded_rect(x, y, width, height, radius, 0.5) {
                checked_outside += 1;
                assert!(
                    r == g && g == b && r >= 254,
                    "pixel ({x}, {y}) overflowed outside rounded background: rgba=({r}, {g}, {b})"
                );
            } else if y >= fill_top && is_inside_rounded_rect(x, y, width, height, radius, 0.5) {
                checked_inside_fill += 1;
                assert!(
                    r > 200 && g < 50 && b < 50,
                    "expected red fill at interior pixel ({x}, {y}), got rgba=({r}, {g}, {b})"
                );
            }
        }
    }

    assert!(checked_outside > 0);
    assert!(checked_inside_fill > 0);
}
