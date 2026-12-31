//! [`oz_core::cost`] for systems: [`timed`] around one, and what it takes is counted under a name.

use bevy::{
    ecs::system::{Adapt, IntoAdapterSystem, RunSystemError, System, SystemIn},
    prelude::*,
};

/// See [`timed`].
#[derive(Clone)]
pub struct Timed(&'static str);

/// A system whose time is counted, for as long as somebody watches. What its commands take when they are
/// carried out is not in it.
pub fn timed<M, S: IntoSystem<(), (), M>>(name: &'static str, system: S) -> IntoAdapterSystem<Timed, S> {
    IntoAdapterSystem::new(Timed(name), system)
}

impl<S: System<In = (), Out = ()>> Adapt<S> for Timed {
    type In = ();
    type Out = ();
    fn adapt(&mut self, input: (), run: impl FnOnce(SystemIn<'_, S>) -> Result<(), RunSystemError>) -> Result<(), RunSystemError> {
        let _part = oz_core::cost::part(self.0);
        run(input)
    }
}
