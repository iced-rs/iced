//! A Markdown viewer, with live editing and remote image loading.
mod icon;

use iced::animation;
use iced::clipboard;
use iced::padding;
use iced::time::{self, Instant, milliseconds};
use iced::widget::{
    button, center_x, container, hover, image, markdown, operation, pick_list, right, row,
    scrollable, sensor, space, text_editor, toggler,
};
use iced::window;
use iced::{Animation, Center, Code, Fill, Font, Function, Subscription, Task, Theme, Widget};

use std::collections::HashMap;
use std::io;
use std::sync::Arc;

fn main() -> iced::Result {
    iced::application::timed(
        Markdown::new,
        Markdown::update,
        Markdown::subscription,
        Markdown::view,
    )
    .fonts([icon::FONT])
    .theme(Markdown::theme)
    .run()
}

struct Markdown {
    content: markdown::Content,
    raw: text_editor::Content,
    images: HashMap<markdown::Uri, Image>,
    mode: Mode,
    theme: Theme,
    now: Instant,
}

enum Mode {
    Preview,
    Stream { content: String, offset: usize },
}

enum Image {
    Loading,
    Ready {
        handle: image::Handle,
        fade_in: Animation<bool>,
    },
    #[allow(dead_code)]
    Errored(Error),
}

#[derive(Debug, Clone)]
enum Message {
    Edit(text_editor::Action),
    Copy(String),
    LinkClicked(markdown::Uri),
    ImageShown(markdown::Uri),
    ImageDownloaded(markdown::Uri, Result<image::Handle, Error>),
    ToggleStream(bool),
    ThemeSelected(Theme),
    NextToken,
    Tick,
}

impl Markdown {
    fn new() -> (Self, Task<Message>) {
        const INITIAL_CONTENT: &str = include_str!("../overview.md");

        (
            Self {
                content: markdown::Content::parse(INITIAL_CONTENT),
                raw: text_editor::Content::with_text(INITIAL_CONTENT),
                images: HashMap::new(),
                mode: Mode::Preview,
                theme: Theme::CatppuccinMocha,
                now: Instant::now(),
            },
            operation::focus_next(),
        )
    }

    fn update(&mut self, message: Message, now: Instant) -> Task<Message> {
        self.now = now;

        match message {
            Message::Edit(action) => {
                let is_edit = action.is_edit();

                self.raw.perform(action);

                if is_edit {
                    self.content = markdown::Content::parse(&self.raw.text());
                    self.mode = Mode::Preview;
                }

                Task::none()
            }
            Message::Copy(content) => clipboard::write(content).discard(),
            Message::LinkClicked(link) => {
                let _ = webbrowser::open(&link);
                Task::none()
            }
            Message::ImageShown(uri) => {
                if self.images.contains_key(&uri) {
                    return Task::none();
                }

                let _ = self.images.insert(uri.clone(), Image::Loading);

                Task::perform(
                    download_image(uri.clone()),
                    Message::ImageDownloaded.with(uri),
                )
            }
            Message::ImageDownloaded(url, result) => {
                let _ = self.images.insert(
                    url,
                    result
                        .map(|handle| Image::Ready {
                            handle,
                            fade_in: Animation::new(false)
                                .quick()
                                .easing(animation::Easing::EaseInOut)
                                .go(true, self.now),
                        })
                        .unwrap_or_else(Image::Errored),
                );

                Task::none()
            }
            Message::ToggleStream(enable_stream) => {
                if enable_stream {
                    self.content = markdown::Content::new();

                    self.mode = Mode::Stream {
                        content: self.raw.text(),
                        offset: 0,
                    };

                    operation::scrollable::snap_to_end("preview", operation::Animation::Auto)
                } else {
                    self.mode = Mode::Preview;

                    Task::none()
                }
            }
            Message::ThemeSelected(theme) => {
                self.theme = theme;

                Task::none()
            }
            Message::NextToken => {
                match &mut self.mode {
                    Mode::Preview => {}
                    Mode::Stream { content, offset } => {
                        if *offset >= content.len() {
                            self.mode = Mode::Preview;
                        } else if let Some(token) = content[*offset..].chars().next() {
                            self.content.push_str(&token.to_string());
                            *offset += token.len_utf8();
                        }
                    }
                }

                Task::none()
            }
            Message::Tick => Task::none(),
        }
    }

    fn view(&self) -> impl Widget<Message> {
        let settings = markdown::Settings::default().line_height(1.5);

        let editor = text_editor(&self.raw)
            .placeholder("Type your Markdown here...")
            .on_action(Message::Edit)
            .height(Fill)
            .padding(settings.spacing)
            .font(Font::MONOSPACE)
            .highlight("markdown");

        let preview = markdown::view_with(
            self.content.items(),
            settings,
            &CustomViewer {
                theme: &self.theme,
                images: &self.images,
                now: self.now,
            },
        );

        row![
            editor,
            hover(
                scrollable(preview)
                    .spacing(settings.spacing)
                    .width(Fill)
                    .height(Fill)
                    .id("preview"),
                right(
                    row![
                        toggler(matches!(self.mode, Mode::Stream { .. }))
                            .label("Stream")
                            .on_toggle(Message::ToggleStream),
                        pick_list(Some(&self.theme), Theme::ALL, Theme::to_string)
                            .on_select(Message::ThemeSelected),
                    ]
                    .spacing(10)
                    .align_y(Center)
                )
                .padding(padding::right(settings.spacing + 10.0))
            )
        ]
        .spacing(settings.spacing)
        .padding(settings.spacing / 2.0)
    }

    fn theme(&self) -> Theme {
        self.theme.clone()
    }

    fn subscription(&self) -> Subscription<Message> {
        let listen_stream = match self.mode {
            Mode::Preview => Subscription::none(),
            Mode::Stream { .. } => time::every(milliseconds(5)).map(|_| Message::NextToken),
        };

        let animate = {
            let is_animating = self.images.values().any(|image| match image {
                Image::Ready { fade_in, .. } => fade_in.is_animating(self.now),
                _ => false,
            });

            if is_animating {
                window::frames().map(|_| Message::Tick)
            } else {
                Subscription::none()
            }
        };

        Subscription::batch([listen_stream, animate])
    }
}

struct CustomViewer<'a> {
    theme: &'a Theme,
    images: &'a HashMap<markdown::Uri, Image>,
    now: Instant,
}

impl<'a> markdown::Viewer<'a, Message> for CustomViewer<'a> {
    fn theme(&self) -> &Theme {
        self.theme
    }

    fn highlighter(&self) -> &dyn markdown::Highlighter<Code> {
        &Code::highlight
    }

    fn on_link_click(url: markdown::Uri) -> Message {
        Message::LinkClicked(url)
    }

    fn image(
        &self,
        _settings: markdown::Settings,
        url: &'a markdown::Uri,
        _title: &'a str,
        _alt: &markdown::Text,
    ) -> impl Widget<Message> + 'a {
        if let Some(Image::Ready { handle, fade_in }) = self.images.get(url) {
            center_x(
                image(handle)
                    .opacity(fade_in.interpolate(0.0, 1.0, self.now))
                    .scale(fade_in.interpolate(1.2, 1.0, self.now)),
            )
            .boxed()
        } else {
            sensor(space())
                .key_ref(url.as_str())
                .delay(milliseconds(500))
                .on_show(|_size| Message::ImageShown(url.clone()))
                .boxed()
        }
    }

    fn code_block(
        &self,
        settings: markdown::Settings,
        _language: Option<&'a str>,
        code: &'a str,
        lines: &'a [markdown::Text],
    ) -> impl Widget<Message> + 'a {
        let code_block = markdown::code_block(self, settings, lines, Message::LinkClicked);

        let copy = button(icon::copy().size(12))
            .padding(2)
            .on_press_with(|| Message::Copy(code.to_owned()))
            .style(button::text);

        hover(
            code_block,
            right(container(copy).style(container::dark)).padding(settings.spacing / 2),
        )
    }
}

async fn download_image(uri: markdown::Uri) -> Result<image::Handle, Error> {
    use std::io;
    use tokio::task;
    use url::Url;

    let bytes = match Url::parse(&uri) {
        Ok(url) if url.scheme() == "http" || url.scheme() == "https" => {
            println!("Trying to download image: {url}");

            let client = reqwest::Client::new();

            client
                .get(url)
                .send()
                .await?
                .error_for_status()?
                .bytes()
                .await?
        }
        _ => {
            return Err(Error::IOFailed(Arc::new(io::Error::other(format!(
                "unsupported uri: {uri}"
            )))));
        }
    };

    let image = task::spawn_blocking(move || {
        Ok::<_, Error>(
            ::image::ImageReader::new(io::Cursor::new(bytes))
                .with_guessed_format()?
                .decode()?
                .to_rgba8(),
        )
    })
    .await??;

    Ok(image::Handle::from_rgba(
        image.width(),
        image.height(),
        image.into_raw(),
    ))
}

#[derive(Debug, Clone)]
enum Error {
    #[allow(dead_code)]
    RequestFailed(Arc<reqwest::Error>),
    #[allow(dead_code)]
    IOFailed(Arc<io::Error>),
    #[allow(dead_code)]
    JoinFailed(Arc<tokio::task::JoinError>),
    #[allow(dead_code)]
    ImageDecodingFailed(Arc<::image::ImageError>),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::RequestFailed(Arc::new(error))
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::IOFailed(Arc::new(error))
    }
}

impl From<tokio::task::JoinError> for Error {
    fn from(error: tokio::task::JoinError) -> Self {
        Self::JoinFailed(Arc::new(error))
    }
}

impl From<::image::ImageError> for Error {
    fn from(error: ::image::ImageError) -> Self {
        Self::ImageDecodingFailed(Arc::new(error))
    }
}
