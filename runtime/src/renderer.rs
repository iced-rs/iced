//! Operate on renderers and query them at runtime.

use crate::core::renderer::operation::Operation;
use crate::core::window;
use crate::{Task, task};

use std::any::{self, Any};
use std::fmt;

/// A renderer Action.
pub enum Action {
    /// Run a renderer operation.
    Operation(any::TypeId, Box<dyn Fn(window::Id, &mut dyn Any) + Send>),
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Operation(arg0, _) => f
                .debug_tuple("Operation")
                .field(arg0)
                .field(&"...")
                .finish(),
        }
    }
}

/// Returns a [`Task`] that performs the given [`Operation`] in the application.
///
/// If the application's renderer doesn't match [`Operation::Renderer`], the task will not return anything.
pub fn operate<O: Operation>(operation: O) -> Task<O::Output> {
    task::channel(|sender| {
        crate::Action::Renderer(Action::Operation(
            any::TypeId::of::<O::Renderer>(),
            Box::new(move |window_id, renderer| {
                if let Some(output) = renderer
                    .downcast_mut::<O::Renderer>()
                    .and_then(|renderer| operation.perform(window_id, renderer))
                {
                    let _ = sender.clone().try_send(output);
                };
            }),
        ))
    })
}
