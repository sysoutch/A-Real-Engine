//! Stands in for C# where it cannot run yet: in browsers and on phones.

use real_engine::prelude::*;

use crate::{is_csharp, Language, Letters, ScriptEvent, Scripts, Settings};

const MISSING: &str = "C# scripts do not run in browsers and on phones yet, only Lua does";

/// Whether the problem was reported.
#[derive(Resource, Default)]
pub(crate) struct Slot(bool);

pub(crate) fn run(world: &mut World, _method: &str, _delta: f32, _events: &[ScriptEvent]) {
    Letters::take(world, Language::CSharp);
    if world.resource::<Slot>().0 {
        return;
    }
    let used = |scripts: &Scripts| scripts.0.iter().any(|script| is_csharp(&script.file));
    let mut all = world.query::<&Scripts>();
    if all.iter(world).any(used) {
        log::error!("{MISSING}");
        world.resource_mut::<Slot>().0 = true;
    }
}

pub(crate) fn properties(_world: &mut World, _file: &str) -> Settings {
    Err(MISSING.into())
}
