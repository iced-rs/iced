//! Operate on renderers and query them at runtime.

use crate::core::renderer::operation::Operation;
use crate::core::window;
use crate::futures::futures::channel::mpsc::Sender;
use crate::{Task, task};

use std::any::{Any, TypeId};
use std::fmt;

/// A renderer Action.
#[derive(Debug)]
pub enum Action {
    /// Run a renderer operation.
    Operation(BoxOperation),
}

/// Returns a [`Task`] that performs the given [`Operation`] in the application.
///
/// If the application's renderer doesn't match [`Operation::Renderer`], the task will not return anything.
pub fn operate<O: Operation>(operation: O) -> Task<O::Output> {
    task::channel(|sender| crate::Action::Renderer(Action::Operation(erase(operation, sender))))
}

/// A type erased [`Operation`].
pub struct BoxOperation(Box<dyn Erased>);

impl fmt::Debug for BoxOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("BoxOperation").field(&"...").finish()
    }
}

impl BoxOperation {
    /// Perform the operation.
    pub fn perform(&self, window_id: window::Id, renderer: &mut dyn Any) {
        self.0.perform(window_id, renderer);
    }

    /// The type the operation accesses.
    pub fn id(&self) -> TypeId {
        self.0.id()
    }
}

fn erase<O: Operation>(operation: O, sender: Sender<O::Output>) -> BoxOperation {
    BoxOperation(Box::new(BlackBox { operation, sender }))
}

struct BlackBox<O: Operation> {
    operation: O,
    sender: Sender<O::Output>,
}

impl<O: Operation> Erased for BlackBox<O> {
    fn perform(&self, window_id: window::Id, renderer: &mut dyn Any) {
        if let Some(output) = renderer
            .downcast_mut::<O::Renderer>()
            .and_then(|renderer| self.operation.perform(window_id, renderer))
        {
            let _ = self.sender.clone().try_send(output);
        };
    }

    fn id(&self) -> TypeId {
        TypeId::of::<O::Renderer>()
    }
}

trait Erased: Send + 'static {
    fn perform(&self, window_id: window::Id, renderer: &mut dyn Any);
    fn id(&self) -> TypeId;
}
