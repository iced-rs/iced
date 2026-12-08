//! Create renderer Operations.

use crate::window;

/// Custom logic that can be performed on a renderer.
///
/// An [`Operation`] can be used to query or modify renderer state,
/// which can influence how an iced application is rendered.
pub trait Operation: Send + 'static {
    /// The value produced by an [`Operation`].
    type Output: Send + 'static;

    /// The renderer the [`Operation`] would access.
    ///
    /// You can use a different type to encode commands
    /// if you wish not to expose the main renderer.
    type Renderer: 'static;

    /// Perform the operation on the given renderer.
    ///
    /// This will be called for every window in your application.
    fn perform(
        &self,
        _window_id: window::Id,
        _renderer: &mut Self::Renderer,
    ) -> Option<Self::Output>;
}
