//! A custom loupe widget that magnifies its content.
use iced::widget::{button, center, column, text};
use iced::{Center, Widget};

use loupe::loupe;

fn main() -> iced::Result {
    iced::run(Loupe::update, Loupe::view)
}

#[derive(Default)]
struct Loupe {
    value: i64,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    Increment,
    Decrement,
}

impl Loupe {
    fn update(&mut self, message: Message) {
        match message {
            Message::Increment => {
                self.value += 1;
            }
            Message::Decrement => {
                self.value -= 1;
            }
        }
    }

    fn view(&self) -> impl Widget<Message> {
        center(loupe(
            3.0,
            column![
                button("Increment").on_press(Message::Increment),
                text(self.value).size(50),
                button("Decrement").on_press(Message::Decrement)
            ]
            .padding(20)
            .align_x(Center),
        ))
    }
}

mod loupe {
    use iced::advanced::Renderer as _;
    use iced::advanced::Shell;
    use iced::advanced::layout::{self, Layout};
    use iced::advanced::renderer;
    use iced::advanced::widget::{self, Widget};
    use iced::mouse;
    use iced::{Color, Event, Length, Rectangle, Renderer, Size, Theme, Transformation};

    pub fn loupe<'a, Message>(
        zoom: f32,
        content: impl iced::Widget<Message> + 'a,
    ) -> Loupe<impl iced::Widget<Message> + 'a>
    where
        Message: 'static,
    {
        Loupe {
            zoom,
            content: content.explain(Color::BLACK),
        }
    }

    pub struct Loupe<W> {
        zoom: f32,
        content: W,
    }

    impl<W> widget::Meta for Loupe<W> {}

    impl<W, Message> Widget<Message, Theme, Renderer> for Loupe<W>
    where
        W: Widget<Message, Theme, Renderer>,
    {
        fn tag(&self) -> widget::tree::Tag {
            self.content.tag()
        }

        fn state(&self) -> widget::tree::State {
            self.content.state()
        }

        fn diff(&mut self, tree: &mut widget::Tree) {
            self.content.diff(tree);
        }

        fn size(&self) -> Size<Length> {
            self.content.size()
        }

        fn layout(
            &mut self,
            tree: &mut widget::Tree,
            renderer: &Renderer,
            limits: &layout::Limits,
            direction: iced::Direction,
        ) {
            self.content.layout(tree, renderer, limits, direction);
        }

        fn update(
            &mut self,
            _tree: &mut widget::Tree,
            _event: &Event,
            layout: Layout,
            cursor: mouse::Cursor,
            _renderer: &Renderer,
            shell: &mut Shell<'_, Message>,
            _viewport: &Rectangle,
        ) {
            if cursor.is_over(layout.bounds().expand(10)) {
                shell.request_redraw();
            }
        }

        fn draw(
            &self,
            tree: &widget::Tree,
            renderer: &mut Renderer,
            theme: &Theme,
            style: &renderer::Style,
            layout: Layout,
            cursor: mouse::Cursor,
            viewport: &Rectangle,
        ) {
            let bounds = layout.bounds();

            if let Some(position) = cursor.position_in(bounds) {
                renderer.with_layer(bounds, |renderer| {
                    renderer.with_transformation(
                        Transformation::translate(
                            bounds.x + position.x * (1.0 - self.zoom),
                            bounds.y + position.y * (1.0 - self.zoom),
                        ) * Transformation::scale(self.zoom)
                            * Transformation::translate(-bounds.x, -bounds.y),
                        |renderer| {
                            self.content.draw(
                                tree,
                                renderer,
                                theme,
                                style,
                                layout,
                                mouse::Cursor::Unavailable,
                                viewport,
                            );
                        },
                    );
                });
            } else {
                self.content
                    .draw(tree, renderer, theme, style, layout, cursor, viewport);
            }
        }

        fn mouse_interaction(
            &self,
            _tree: &widget::Tree,
            layout: Layout,
            cursor: mouse::Cursor,
            _viewport: &Rectangle,
            _renderer: &Renderer,
        ) -> mouse::Interaction {
            if cursor.is_over(layout.bounds()) {
                mouse::Interaction::ZoomIn
            } else {
                mouse::Interaction::None
            }
        }
    }
}
