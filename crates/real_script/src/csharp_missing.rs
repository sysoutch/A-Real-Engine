//! Stands in for C# where it cannot run yet: in apps for phones. Browsers have it.

use real_engine::prelude::*;

use crate::{Language, Letters, ScriptEvent, Scripts, Settings};

const MISSING: &str = "C# scripts do not run in apps for phones yet, only Lua and JavaScript do";

/// Whether the problem was reported.
#[derive(Resource, Default)]
pub(crate) struct Slot(bool);

pub(crate) fn run(world: &mut World, _method: &str, _delta: f32, _events: &[ScriptEvent]) {
    Letters::take(world, Language::CSharp);
    if world.resource::<Slot>().0 {
        return;
    }
    let used = |scripts: &Scripts| scripts.use_language(Language::CSharp);
    let mut all = world.query::<&Scripts>();
    if all.iter(world).any(used) {
        log::error!("{MISSING}");
        world.resource_mut::<Slot>().0 = true;
    }
}

pub(crate) fn properties(_world: &mut World, _file: &str) -> Settings {
    Err(MISSING.into())
}
