//! Which object a message in the log comes from.

use std::cell::Cell;

use real_engine::prelude::Entity;

use crate::data::Data;

thread_local! {
    static SPEAKER: Cell<Option<Entity>> = const { Cell::new(None) };
}

/// The object whose script writes the message that is being logged. For loggers, which are called at once and on the
/// same thread.
pub fn speaker() -> Option<Entity> {
    SPEAKER.get()
}

/// Logs something for the object that a language names, if it knows one.
pub(crate) fn speaks(object: Option<&Data>, log: impl FnOnce()) {
    let object = match object {
        Some(Data::Entity(entity)) => Some(*entity),
        _ => None,
    };
    let before = SPEAKER.replace(object);
    log();
    SPEAKER.set(before);
}
