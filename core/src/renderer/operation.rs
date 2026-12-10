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

/// Create an [`Operation`] that only runs once on a target window.
///
/// If no target window is provided, then any window will be used.
pub fn once<Output, Renderer>(
    target_window: Option<window::Id>,
    operate: impl FnOnce(&mut Renderer) -> Output + Send + 'static,
) -> impl Operation
where
    Output: Send + 'static,
    Renderer: 'static,
{
    use std::cell::Cell;
    use std::marker::PhantomData;

    struct Once<O, R, F> {
        operate: Cell<Option<F>>,
        target_window: Option<window::Id>,
        _phantom: PhantomData<fn(&mut R) -> O>,
    }

    impl<O, R, F> Operation for Once<O, R, F>
    where
        O: Send + 'static,
        R: 'static,
        F: FnOnce(&mut R) -> O + Send + 'static,
    {
        type Output = O;
        type Renderer = R;

        fn perform(
            &self,
            window_id: window::Id,
            renderer: &mut Self::Renderer,
        ) -> Option<Self::Output> {
            if self.target_window.is_none_or(|target| target == window_id) {
                self.operate.take().map(|operate| operate(renderer))
            } else {
                None
            }
        }
    }

    Once {
        operate: Cell::new(Some(operate)),
        target_window,
        _phantom: PhantomData,
    }
}
