//! A custom widget that draws and clips text from a `cosmic_text::Buffer` using `vello_cpu`.
use iced::advanced::graphics::text;
use iced::advanced::graphics::text::cosmic_text::{Attrs, Buffer, Metrics, Shaping, Weight};
use iced::advanced::{Layout, layout, renderer, widget};
use iced::widget::{center, column, slider};
use iced::{Backend, Center, Fill, Length, Point, Rectangle, Shrink, Size, Theme, Widget, mouse};

use std::sync::Arc;

fn main() -> iced::Result {
    iced::application(RawText::new, RawText::update, RawText::view)
        .title("Raw text on vello_cpu")
        .backend(Backend::Software)
        .window_size((480.0, 200.0))
        .run()
}

struct RawText {
    buffer: Arc<Buffer>,
    split: u8,
}

impl RawText {
    fn new() -> Self {
        let mut fonts = text::font_system().write().expect("Write font system");
        let mut buffer = Buffer::new(fonts.raw(), Metrics::new(56.0, 88.0));
        buffer.set_text(
            "Hello, iced!",
            &Attrs::new().weight(Weight::BOLD),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(fonts.raw(), false);

        // The renderer only holds a weak reference until the frame is drawn.
        Self {
            buffer: Arc::new(buffer),
            split: 50,
        }
    }

    fn update(&mut self, split: u8) {
        self.split = split;
    }

    fn view(&self) -> impl Widget<u8> {
        center(column![self, slider(0..=100, self.split, |value| value)].spacing(20)).padding(32)
    }
}

impl widget::Meta for &RawText {}

impl<Message, Renderer> widget::Widget<Message, Theme, Renderer> for &RawText
where
    Renderer: renderer::Renderer + text::Renderer,
{
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Shrink)
    }

    fn layout(&mut self, tree: &mut widget::Tree, _renderer: &Renderer, limits: &layout::Limits) {
        tree.size = limits.resolve(Fill, Shrink, text::measure(&self.buffer).0);
    }

    fn draw(
        &self,
        _tree: &widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = Rectangle::with_size(layout.size());
        let position = bounds.anchor(text::measure(&self.buffer).0, Center, Center);
        let split = (bounds.width * f32::from(self.split) / 100.0).round();
        let left = Rectangle {
            width: split,
            ..bounds
        };
        let right = Rectangle {
            x: split,
            width: bounds.width - split,
            ..bounds
        };
        let background = theme.palette().background.base.color;

        renderer.with_translation(layout.position() - Point::ORIGIN, |renderer| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: left,
                    ..renderer::Quad::default()
                },
                style.text_color,
            );

            for (clip_bounds, color) in [(left, background), (right, style.text_color)] {
                renderer.fill_raw(text::Raw {
                    buffer: Arc::downgrade(&self.buffer),
                    position,
                    color,
                    clip_bounds,
                });
            }
        });
    }
}
