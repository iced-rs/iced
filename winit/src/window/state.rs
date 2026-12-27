use crate::conversion;
use crate::core::renderer;
use crate::core::{Color, Size};
use crate::core::{mouse, theme, window};
use crate::graphics::Viewport;
use crate::program::{self, Program};

use winit::event::{Touch, TouchPhase, WindowEvent};
use winit::window::Window;

use std::fmt::{Debug, Formatter};

/// The state of the window of a [`Program`].
pub struct State<P: Program>
where
    P::Theme: theme::Base,
{
    title: String,
    viewport: Viewport,
    surface_version: u64,
    cursor_position: Option<winit::dpi::PhysicalPosition<f64>>,
    fingers: Fingers,
    modifiers: winit::keyboard::ModifiersState,
    theme: Option<P::Theme>,
    theme_mode: theme::Mode,
    default_theme: P::Theme,
    style: theme::Style,
}

impl<P: Program> Debug for State<P>
where
    P::Theme: theme::Base,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("window::State")
            .field("title", &self.title)
            .field("viewport", &self.viewport)
            .field("cursor_position", &self.cursor_position)
            .field("style", &self.style)
            .finish()
    }
}

impl<P: Program> State<P>
where
    P::Theme: theme::Base,
{
    /// Creates a new [`State`] for the provided [`Program`]'s `window`.
    pub fn new(
        program: &program::Instance<P>,
        window_id: window::Id,
        window: &Window,
        system_theme: theme::Mode,
    ) -> Self {
        let title = program.title(window_id);
        let scale_factor = program.scale_factor(window_id);
        let theme = program.theme(window_id);
        let theme_mode = theme.as_ref().map(theme::Base::mode).unwrap_or_default();
        let default_theme = <P::Theme as theme::Base>::default(system_theme);
        let style = program.style(theme.as_ref().unwrap_or(&default_theme));

        let viewport = {
            let physical_size = window.inner_size();

            Viewport::with_physical_size(
                Size::new(physical_size.width, physical_size.height),
                renderer::Scale {
                    window: window.scale_factor() as f32,
                    application: scale_factor,
                },
            )
        };

        Self {
            title,
            viewport,
            surface_version: 0,
            cursor_position: None,
            fingers: Fingers::default(),
            modifiers: winit::keyboard::ModifiersState::default(),
            theme,
            theme_mode,
            default_theme,
            style,
        }
    }

    pub fn viewport(&self) -> &Viewport {
        &self.viewport
    }

    pub fn surface_version(&self) -> u64 {
        self.surface_version
    }

    pub fn physical_size(&self) -> Size<u32> {
        self.viewport.physical_size()
    }

    pub fn logical_size(&self) -> Size<f32> {
        self.viewport.logical_size()
    }

    pub fn scale(&self) -> renderer::Scale {
        self.viewport.scale()
    }

    pub fn scale_factor(&self) -> f32 {
        self.viewport.scale_factor()
    }

    pub fn cursor(&self) -> mouse::Cursor {
        self.cursor_position
            .map(|cursor_position| {
                conversion::cursor_position(cursor_position, self.viewport.scale_factor())
            })
            .map(mouse::Cursor::Available)
            .unwrap_or(mouse::Cursor::Unavailable)
    }

    pub fn modifiers(&self) -> winit::keyboard::ModifiersState {
        self.modifiers
    }

    /// Clears the cursor position if the last finger has lifted, so widgets
    /// do not stay hovered after a tap. Returns whether it was cleared.
    ///
    /// Call it after the events of a batch and their actions are processed:
    /// the lift itself still needs the position.
    pub fn clear_lifted_cursor(&mut self) -> bool {
        if !std::mem::take(&mut self.fingers.is_lifted) {
            return false;
        }

        self.cursor_position = None;

        true
    }

    pub fn theme(&self) -> &P::Theme {
        self.theme.as_ref().unwrap_or(&self.default_theme)
    }

    pub fn theme_mode(&self) -> theme::Mode {
        self.theme_mode
    }

    pub fn background_color(&self) -> Color {
        self.style.background_color
    }

    pub fn text_color(&self) -> Color {
        self.style.text_color
    }

    pub fn update(&mut self, program: &program::Instance<P>, window: &Window, event: &WindowEvent) {
        match event {
            WindowEvent::Resized(new_size) => {
                let size = Size::new(new_size.width, new_size.height);

                self.viewport = Viewport::with_physical_size(
                    size,
                    renderer::Scale {
                        window: window.scale_factor() as f32,
                        application: self.viewport.scale().application,
                    },
                );
                self.surface_version += 1;
            }
            WindowEvent::ScaleFactorChanged {
                scale_factor: new_scale_factor,
                ..
            } => {
                let size = self.viewport.physical_size();

                self.viewport = Viewport::with_physical_size(
                    size,
                    renderer::Scale {
                        window: *new_scale_factor as f32,
                        application: self.viewport.scale().application,
                    },
                );
                self.surface_version += 1;
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = Some(*position);
                self.fingers.is_lifted = false;
            }
            WindowEvent::Touch(Touch {
                location: position,
                phase,
                id,
                ..
            }) => {
                self.cursor_position = Some(*position);
                self.fingers.update(*phase, *id);
            }
            WindowEvent::Focused(false) => {
                // A finger whose lift was missed would keep the cursor forever
                self.fingers.pressed.clear();
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor_position = None;
            }
            WindowEvent::ModifiersChanged(new_modifiers) => {
                self.modifiers = new_modifiers.state();
            }
            WindowEvent::ThemeChanged(theme) => {
                self.default_theme =
                    <P::Theme as theme::Base>::default(conversion::theme_mode(*theme));

                if self.theme.is_none() {
                    self.style = program.style(&self.default_theme);
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }

    pub fn synchronize(
        &mut self,
        program: &program::Instance<P>,
        window_id: window::Id,
        window: &Window,
    ) {
        // Update window title
        let new_title = program.title(window_id);

        if self.title != new_title {
            window.set_title(&new_title);
            self.title = new_title;
        }

        // Update scale factor
        let new_scale_factor = program.scale_factor(window_id);

        if self.viewport.scale().application != new_scale_factor {
            self.viewport = Viewport::with_physical_size(
                self.viewport.physical_size(),
                renderer::Scale {
                    window: window.scale_factor() as f32,
                    application: new_scale_factor,
                },
            );
        }

        // Update theme and appearance
        self.theme = program.theme(window_id);
        self.style = program.style(self.theme());

        let new_mode = self
            .theme
            .as_ref()
            .map(theme::Base::mode)
            .unwrap_or_default();

        if self.theme_mode != new_mode {
            #[cfg(not(target_os = "linux"))]
            {
                window.set_theme(conversion::window_theme(new_mode));

                // Assume the old mode matches the system one
                // We will be notified otherwise
                if new_mode == theme::Mode::None {
                    self.default_theme = <P::Theme as theme::Base>::default(self.theme_mode);

                    if self.theme.is_none() {
                        self.style = program.style(&self.default_theme);
                    }
                }
            }

            #[cfg(target_os = "linux")]
            {
                // mundy always notifies system theme changes, so we
                // just restore the default theme mode.
                let new_mode = if new_mode == theme::Mode::None {
                    theme::Base::mode(&self.default_theme)
                } else {
                    new_mode
                };

                window.set_theme(conversion::window_theme(new_mode));
            }

            self.theme_mode = new_mode;
        }
    }
}

/// The fingers touching a window.
#[derive(Debug, Default)]
struct Fingers {
    pressed: Vec<u64>,
    /// Whether the last finger lifted or was lost.
    is_lifted: bool,
}

impl Fingers {
    fn update(&mut self, phase: TouchPhase, id: u64) {
        match phase {
            TouchPhase::Started => {
                if !self.pressed.contains(&id) {
                    self.pressed.push(id);
                }

                self.is_lifted = false;
            }
            TouchPhase::Moved => {}
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.pressed.retain(|pressed| *pressed != id);
                self.is_lifted = self.pressed.is_empty();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifted_once_the_last_finger_lifts() {
        let mut fingers = Fingers::default();

        fingers.update(TouchPhase::Started, 1);
        fingers.update(TouchPhase::Started, 2);
        fingers.update(TouchPhase::Ended, 1);
        assert!(!fingers.is_lifted);

        fingers.update(TouchPhase::Cancelled, 2);
        assert!(fingers.is_lifted);

        fingers.update(TouchPhase::Started, 3);
        assert!(!fingers.is_lifted);
    }
}
