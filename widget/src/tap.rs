//! Fire touch presses on lift.
use crate::core::mouse;
use crate::core::touch;
use crate::core::{Event, Rectangle, Shell};

/// A finger pressed on a widget that acts when the finger lifts.
///
/// A drag that turns into a scroll cancels the press: the enclosing
/// [`Scrollable`](crate::Scrollable) sends [`touch::Event::FingerLost`].
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Tap(Option<touch::Finger>);

impl Tap {
    /// Processes an [`Event`] for a widget with the given `bounds` that acts
    /// on a left mouse press, or on a tap.
    ///
    /// Returns `true` when the widget is pressed, and captures the event.
    pub fn press<Message>(
        &mut self,
        event: &Event,
        cursor: mouse::Cursor,
        bounds: Rectangle,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            let is_over = cursor.is_over(bounds);

            if is_over {
                shell.capture_event();
            }

            is_over
        } else {
            self.update(event, cursor, bounds, shell)
        }
    }

    /// Processes a touch [`Event`] for a widget with the given `bounds`.
    ///
    /// Returns `true` when a tap ends over the widget.
    pub fn update<Message>(
        &mut self,
        event: &Event,
        cursor: mouse::Cursor,
        bounds: Rectangle,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        match *event {
            Event::Touch(touch::Event::FingerPressed { id, .. })
                if self.0.is_none() && cursor.is_over(bounds) =>
            {
                self.0 = Some(id);
                shell.capture_event();

                false
            }
            Event::Touch(touch::Event::FingerLifted { id, .. }) if self.0 == Some(id) => {
                self.0 = None;

                if cursor.is_over(bounds) {
                    shell.capture_event();

                    true
                } else {
                    false
                }
            }
            Event::Touch(touch::Event::FingerLost { id, .. }) if self.0 == Some(id) => {
                self.0 = None;

                false
            }
            _ => false,
        }
    }
}
