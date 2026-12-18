//! A 3-column panel with heavy static content and a few small animations.
//!
//! Each frame only damages a few small regions, so the software renderer
//! should skip every quad, shadow and text block that lies outside of them.
//!
//! Run it with the software renderer forced:
//!
//! ```sh
//! ICED_BACKEND=vello-cpu cargo run --release -p damage_culling
//! ```
use iced::border;
use iced::time::Instant;
use iced::widget::{Element, button, checkbox, column, container, progress_bar, row, space, text};
use iced::window;
use iced::{Background, Border, Center, Color, Fill, Shadow, Subscription, Vector, Widget};

fn main() -> iced::Result {
    iced::application(Example::new, Example::update, Example::view)
        .subscription(Example::subscription)
        .window_size((1000.0, 640.0))
        .run()
}

struct Example {
    start: Instant,
    now: Instant,
    frames: u64,
    is_animating: bool,
    is_heavy: bool,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    Frame(Instant),
    ToggleAnimation,
    ToggleHeavy(bool),
}

const LOREM: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do \
    eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, \
    quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.";

impl Example {
    fn new() -> Self {
        let now = Instant::now();

        Self {
            start: now,
            now,
            frames: 0,
            is_animating: true,
            is_heavy: true,
        }
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Frame(now) => {
                self.now = now;
                self.frames += 1;
            }
            Message::ToggleAnimation => {
                self.is_animating = !self.is_animating;
            }
            Message::ToggleHeavy(is_heavy) => {
                self.is_heavy = is_heavy;
            }
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        if self.is_animating {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        }
    }

    fn view(&self) -> impl Widget<Message> {
        let t = (self.now - self.start).as_secs_f32();
        let wave = (t * 2.0).sin() * 0.5 + 0.5;

        let controls = row![
            button(if self.is_animating { "Pause" } else { "Resume" })
                .on_press(Message::ToggleAnimation),
            checkbox(self.is_heavy)
                .label("Heavy static content")
                .on_toggle(Message::ToggleHeavy),
            space::horizontal(),
            // Animated: a frame counter in the top-right corner.
            text!("frame {}", self.frames).size(14),
        ]
        .spacing(16)
        .align_y(Center);

        // Animated: a progress bar at the top of the first column.
        let first = card(
            "Progress",
            column![
                progress_bar(0.0..=1.0, wave).girth(8),
                heavy(self.is_heavy, 4)
            ]
            .spacing(12)
            .boxed(),
        );

        let second = card("Static", heavy(self.is_heavy, 6));

        // Animated: a pulsing dot at the bottom of the third column.
        let size = 8.0 + 24.0 * wave;

        let dot = container(space::horizontal())
            .width(size)
            .height(size)
            .style(|_theme| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.95, 0.45, 0.2))),
                border: border::rounded(16),
                ..container::Style::default()
            });

        let third = card(
            "Pulse",
            column![
                heavy(self.is_heavy, 3),
                space::vertical(),
                container(dot).center_x(Fill).center_y(36),
            ]
            .spacing(12)
            .height(Fill)
            .boxed(),
        );

        // A big rounded panel with a large shadow behind everything. It
        // crosses every damaged region, like a popup would.
        let panel = container(
            column![
                controls,
                row![first, second, third].spacing(16).height(Fill)
            ]
            .spacing(16),
        )
        .padding(20)
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.16, 0.17, 0.2))),
            border: border::rounded(24),
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.6),
                offset: Vector::new(0.0, 8.0),
                blur_radius: 40.0,
            },
            text_color: Some(Color::from_rgb(0.9, 0.9, 0.92)),
            ..container::Style::default()
        });

        container(panel)
            .padding(40)
            .style(|_theme| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.08, 0.08, 0.1))),
                ..container::Style::default()
            })
            .width(Fill)
            .height(Fill)
    }
}

fn card<'a>(title: &'a str, content: Element<'a, Message>) -> Element<'a, Message> {
    container(column![text(title).size(20), content].spacing(12))
        .padding(16)
        .width(Fill)
        .height(Fill)
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.22, 0.23, 0.27))),
            border: Border {
                color: Color::from_rgb(0.35, 0.36, 0.42),
                width: 1.0,
                radius: border::radius(16),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 16.0,
            },
            ..container::Style::default()
        })
        .boxed()
}

fn heavy<'a>(is_heavy: bool, count: usize) -> Element<'a, Message> {
    if !is_heavy {
        return space::horizontal().boxed();
    }

    column((0..count).map(|i| {
        container(
            text(if i % 2 == 0 {
                LOREM
            } else {
                "Short line of static text"
            })
            .size(13),
        )
        .padding(10)
        .width(Fill)
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.28, 0.29, 0.34))),
            border: border::rounded(10),
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 6.0,
            },
            ..container::Style::default()
        })
    }))
    .spacing(8)
    .boxed()
}
