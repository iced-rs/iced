//! Run a simulation of your application without side effects.
use crate::core;
use crate::core::event;
use crate::core::font;
use crate::core::keyboard;
use crate::core::mouse;
use crate::core::shell;
use crate::core::theme;
use crate::core::time;
use crate::core::touch;
use crate::core::widget;
use crate::core::window;
use crate::core::{Event, Point, Settings, Size, SmolStr, Widget};
use crate::renderer;
use crate::runtime::UserInterface;
use crate::runtime::user_interface;
use crate::selector::Bounded;
use crate::{Error, Selector};

use std::borrow::Cow;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A user interface that can be interacted with and inspected programmatically.
pub struct Simulator<'a, Message, Theme = core::Theme, Renderer = renderer::Renderer> {
    raw: UserInterface<'a, Message, Theme, Renderer>,
    renderer: Renderer,
    size: Size,
    cursor: mouse::Cursor,
    messages: shell::Bus<Message>,
}

impl<'a, Message, Theme, Renderer> Simulator<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: theme::Base + 'a,
    Renderer: core::Renderer + core::renderer::Headless + 'a,
{
    /// Creates a new [`Simulator`] with default [`Settings`] and a default size (1024x768).
    pub fn new(element: impl Widget<Message, Theme, Renderer> + 'a) -> Self {
        Self::with_settings(Settings::default(), element)
    }

    /// Creates a new [`Simulator`] with the given [`Settings`] and a default size (1024x768).
    pub fn with_settings(
        settings: Settings,
        element: impl Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        Self::with_size(settings, window::Settings::default().size, element)
    }

    /// Creates a new [`Simulator`] with the given [`Settings`] and size.
    pub fn with_size(
        settings: Settings,
        size: impl Into<Size>,
        element: impl Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        let size = size.into();

        for font in settings.fonts {
            load_font(font).expect("Font must be valid");
        }

        let mut renderer = {
            let backend = env::var("ICED_TEST_BACKEND").ok();

            crate::futures::futures::executor::block_on(Renderer::new(
                core::renderer::Settings {
                    font: settings.font,
                    text_size: settings.text_size,
                    line_height: settings.line_height,
                    metrics_hinting: settings.metrics_hinting,
                },
                backend.as_deref(),
            ))
            .expect("Create new headless renderer")
        };

        let raw = UserInterface::build(
            element,
            size,
            user_interface::Cache::default(),
            &mut renderer,
        );

        Simulator {
            raw,
            renderer,
            size,
            cursor: mouse::Cursor::Unavailable,
            messages: shell::Bus::new(),
        }
    }

    /// Finds the target of the given widget [`Selector`] in the [`Simulator`].
    pub fn find<S>(&mut self, selector: S) -> Result<S::Output, Error>
    where
        S: Selector + Send,
        S::Output: Clone + Send,
    {
        use widget::Operation;

        let description = selector.description();
        let mut operation = selector.find();

        self.raw.operate(
            &self.renderer,
            &mut widget::operation::black_box(&mut operation),
        );

        match operation.finish() {
            widget::operation::Outcome::Some(output) => output.ok_or(Error::SelectorNotFound {
                selector: description,
            }),
            _ => Err(Error::SelectorNotFound {
                selector: description,
            }),
        }
    }

    /// Points the mouse cursor at the given position in the [`Simulator`].
    ///
    /// This does _not_ produce mouse movement events!
    pub fn point_at(&mut self, position: impl Into<Point>) {
        self.cursor = mouse::Cursor::Available(position.into());
    }

    /// Applies a [`widget::Operation`] to the [`Simulator`]'s widget tree.
    pub fn operate(&mut self, operation: &mut dyn widget::Operation) {
        self.raw.operate(&self.renderer, operation);
    }

    /// Rebuilds the [`Simulator`]'s user interface with a new `element`,
    /// preserving the state of widgets with an unchanged id.
    pub fn rebuild(mut self, element: impl Widget<Message, Theme, Renderer> + 'a) -> Self {
        let cache = self.raw.into_cache();

        Self {
            raw: UserInterface::build(element, self.size, cache, &mut self.renderer),
            renderer: self.renderer,
            size: self.size,
            cursor: self.cursor,
            messages: self.messages,
        }
    }

    /// Resizes the [`Simulator`]'s window to the given `size`, relaying out
    /// the user interface and preserving widget state.
    pub fn resize(mut self, size: impl Into<Size>) -> Self {
        let size = size.into();

        self.raw = self.raw.relayout(size, &mut self.renderer);
        self.size = size;

        self
    }

    /// Clicks the [`Bounded`] target found by the given [`Selector`], if any.
    ///
    /// This consists in:
    /// - Pointing the mouse cursor at the center of the [`Bounded`] target.
    /// - Simulating a [`click`].
    pub fn click<S>(&mut self, selector: S) -> Result<S::Output, Error>
    where
        S: Selector + Send,
        S::Output: Bounded + Clone + Send + Sync + 'static,
    {
        let target = self.find(selector)?;

        let Some(visible_bounds) = target.visible_bounds() else {
            return Err(Error::TargetNotVisible {
                target: Arc::new(target),
            });
        };

        self.point_at(visible_bounds.center());

        let _ = self.simulate(click());

        Ok(target)
    }

    /// Simulates a key press, followed by a release, in the [`Simulator`].
    pub fn tap_key(&mut self, key: impl Into<keyboard::Key>) -> event::Status {
        self.simulate(tap_key(key, None))
            .first()
            .copied()
            .unwrap_or(event::Status::Ignored)
    }

    /// Simulates a user typing in the keyboard the given text in the [`Simulator`].
    pub fn typewrite(&mut self, text: &str) -> event::Status {
        let statuses = self.simulate(typewrite(text));

        statuses
            .into_iter()
            .fold(event::Status::Ignored, event::Status::merge)
    }

    /// Scrolls with the given [`delta`] in the [`Simulator`].
    ///
    /// The mouse cursor must be over the content being scrolled for the
    /// scroll to be applied, e.g. via [`Self::point_at`].
    ///
    /// [`delta`]: crate::core::mouse::ScrollDelta
    pub fn scroll(&mut self, delta: mouse::ScrollDelta) -> event::Status {
        let statuses = self.simulate(scroll(delta));

        statuses
            .into_iter()
            .fold(event::Status::Ignored, event::Status::merge)
    }

    /// Simulates the given raw sequence of events in the [`Simulator`].
    pub fn simulate(&mut self, events: impl IntoIterator<Item = Event>) -> Vec<event::Status> {
        let events: Vec<Event> = events.into_iter().collect();

        let (_state, statuses) = self.raw.update(
            &window::Headless,
            &shell::Waker::noop(),
            &events,
            self.cursor,
            &mut self.renderer,
            &mut self.messages,
        );

        statuses
    }

    /// Simulates a finger pressing at the given position in the [`Simulator`].
    ///
    /// The mouse cursor follows the finger, as in a real shell.
    pub fn press_finger(&mut self, position: impl Into<Point>) -> event::Status {
        let position = position.into();
        self.point_at(position);

        self.touch(touch::Event::FingerPressed {
            id: FINGER,
            position,
        })
    }

    /// Simulates the pressed finger moving to the given position in the
    /// [`Simulator`].
    pub fn move_finger(&mut self, position: impl Into<Point>) -> event::Status {
        let position = position.into();
        self.point_at(position);

        self.touch(touch::Event::FingerMoved {
            id: FINGER,
            position,
        })
    }

    /// Simulates the pressed finger lifting at its current position in the
    /// [`Simulator`].
    pub fn lift_finger(&mut self) -> event::Status {
        let position = self.cursor.position().unwrap_or(Point::ORIGIN);

        self.touch(touch::Event::FingerLifted {
            id: FINGER,
            position,
        })
    }

    /// Simulates a tap (a finger press and lift) at the given position in the
    /// [`Simulator`].
    pub fn tap(&mut self, position: impl Into<Point>) -> event::Status {
        let status = self.press_finger(position);

        status.merge(self.lift_finger())
    }

    fn touch(&mut self, event: touch::Event) -> event::Status {
        self.simulate([Event::Touch(event)])
            .first()
            .copied()
            .unwrap_or(event::Status::Ignored)
    }

    /// Draws the interface in the [`Simulator`] with the given theme.
    ///
    /// A `RedrawRequested` event is processed before drawing.
    pub fn draw(&mut self, theme: &Theme) {
        let base = theme.base();

        let _ = self.raw.update(
            &window::Headless,
            &shell::Waker::noop(),
            &[Event::Window(window::Event::RedrawRequested(
                time::Instant::now(),
            ))],
            self.cursor,
            &mut self.renderer,
            &mut self.messages,
        );

        self.raw.draw(
            &mut self.renderer,
            theme,
            &core::renderer::Style {
                text_color: base.text_color,
            },
            self.cursor,
        );
    }

    /// Draws and takes a [`Snapshot`] of the interface in the [`Simulator`].
    pub fn snapshot(&mut self, theme: &Theme) -> Result<Snapshot, Error> {
        let base = theme.base();

        self.draw(theme);

        let scale_factor = 2.0;

        let physical_size = Size::new(
            (self.size.width * scale_factor).round() as u32,
            (self.size.height * scale_factor).round() as u32,
        );

        let rgba = self
            .renderer
            .screenshot(physical_size, scale_factor, base.background_color);

        Ok(Snapshot {
            screenshot: window::Screenshot::new(rgba, physical_size, scale_factor),
            renderer: self.renderer.name(),
        })
    }

    /// Turns the [`Simulator`] into the sequence of messages produced by any interactions.
    pub fn into_messages(self) -> impl Iterator<Item = Message> + use<Message, Theme, Renderer> {
        self.messages.into_iter()
    }

    /// Returns the messages published so far, clearing the queue.
    pub fn drain(&mut self) -> impl Iterator<Item = Message> {
        self.messages.drain().map(|(message, _)| message)
    }
}

/// A frame of a user interface rendered by a [`Simulator`].
#[derive(Debug, Clone)]
pub struct Snapshot {
    screenshot: window::Screenshot,
    renderer: String,
}

impl Snapshot {
    /// Compares the [`Snapshot`] with the PNG image found in the given path, returning
    /// `true` if they are identical.
    ///
    /// If the PNG image does not exist, it will be created by the [`Snapshot`] for future
    /// testing and `true` will be returned.
    pub fn matches_image(&self, path: impl AsRef<Path>) -> Result<bool, Error> {
        let path = self.path(path, "png");

        if path.exists() {
            let file = fs::File::open(&path)?;
            let decoder = png::Decoder::new(io::BufReader::new(file));

            let mut reader = decoder.read_info()?;
            let n = reader
                .output_buffer_size()
                .expect("snapshot should fit in memory");
            let mut bytes = vec![0; n];
            let info = reader.next_frame(&mut bytes)?;

            Ok(self.screenshot.rgba == bytes[..info.buffer_size()])
        } else {
            if let Some(directory) = path.parent() {
                fs::create_dir_all(directory)?;
            }

            let file = fs::File::create(path)?;

            let mut encoder = png::Encoder::new(
                file,
                self.screenshot.size.width,
                self.screenshot.size.height,
            );
            encoder.set_color(png::ColorType::Rgba);

            let mut writer = encoder.write_header()?;
            writer.write_image_data(&self.screenshot.rgba)?;
            writer.finish()?;

            Ok(true)
        }
    }

    /// Compares the [`Snapshot`] with the SHA-256 hash file found in the given path, returning
    /// `true` if they are identical.
    ///
    /// If the hash file does not exist, it will be created by the [`Snapshot`] for future
    /// testing and `true` will be returned.
    pub fn matches_hash(&self, path: impl AsRef<Path>) -> Result<bool, Error> {
        use sha2::{Digest, Sha256};

        let path = self.path(path, "sha256");

        let hash = {
            let mut hasher = Sha256::new();
            hasher.update(&self.screenshot.rgba);
            format!("{:x}", hasher.finalize())
        };

        if path.exists() {
            let saved_hash = fs::read_to_string(&path)?;

            Ok(hash == saved_hash)
        } else {
            if let Some(directory) = path.parent() {
                fs::create_dir_all(directory)?;
            }

            fs::write(path, hash)?;
            Ok(true)
        }
    }

    fn path(&self, path: impl AsRef<Path>, extension: &str) -> PathBuf {
        let path = path.as_ref();

        path.with_file_name(format!(
            "{name}-{renderer}",
            name = path
                .file_stem()
                .map(std::ffi::OsStr::to_string_lossy)
                .unwrap_or_default(),
            renderer = self.renderer
        ))
        .with_extension(extension)
    }
}

/// The finger of the touch helpers of a [`Simulator`].
const FINGER: touch::Finger = touch::Finger(0);

/// Creates a new [`Simulator`].
///
/// This is just a function version of [`Simulator::new`].
pub fn simulator<'a, Message, Theme, Renderer>(
    element: impl Widget<Message, Theme, Renderer> + 'a,
) -> Simulator<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: theme::Base + 'a,
    Renderer: core::Renderer + core::renderer::Headless + 'a,
{
    Simulator::new(element)
}

/// Returns the sequence of events of a click.
pub fn click() -> impl Iterator<Item = Event> {
    [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]
    .into_iter()
}

/// Returns the sequence of events of a scroll, with the given [`delta`].
///
/// [`delta`]: crate::core::mouse::ScrollDelta
pub fn scroll(delta: mouse::ScrollDelta) -> impl Iterator<Item = Event> {
    std::iter::once(Event::Mouse(mouse::Event::WheelScrolled { delta }))
}

/// Returns the sequence of events of a key press.
pub fn press_key(key: impl Into<keyboard::Key>, text: Option<SmolStr>) -> Event {
    let key = key.into();

    Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::default(),
        repeat: false,
        text,
    })
}

/// Returns the sequence of events of a key release.
pub fn release_key(key: impl Into<keyboard::Key>) -> Event {
    let key = key.into();

    Event::Keyboard(keyboard::Event::KeyReleased {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::default(),
    })
}

/// Returns the sequence of events of a "key tap" (i.e. pressing and releasing a key).
pub fn tap_key(
    key: impl Into<keyboard::Key>,
    text: Option<SmolStr>,
) -> impl Iterator<Item = Event> {
    let key = key.into();

    [press_key(key.clone(), text), release_key(key)].into_iter()
}

/// Returns the sequence of events of typewriting the given text in a keyboard.
pub fn typewrite(text: &str) -> impl Iterator<Item = Event> + '_ {
    text.chars()
        .map(|c| SmolStr::new_inline(&c.to_string()))
        .flat_map(|c| tap_key(keyboard::Key::Character(c.clone()), Some(c)))
}

fn load_font(font: Cow<'static, [u8]>) -> Result<(), font::Error> {
    renderer::graphics::text::font_system()
        .write()
        .expect("Write to font system")
        .load_font(font);

    Ok(())
}
