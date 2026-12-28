//! The tool that turns the whole scene into fake 3D.

use std::fmt::Write;
use std::time::Duration;

use serde_json::Value;

use super::tools::{counted, done, text, Answer, Context};
use crate::sprites::scene::{Choice, FakeLook, Sharpness};

/// How long an assistant waits. What is done until then stays.
const LONGEST: Duration = Duration::from_secs(240);

/// One of a few choices by its name, or the one there is.
fn one_of<T: Copy>(
    arguments: &Value,
    name: &str,
    all: &[T],
    label: fn(T) -> &'static str,
) -> Result<Option<T>, String> {
    let Some(wanted) = text(arguments, name) else {
        return Ok(None);
    };
    let found = all
        .iter()
        .find(|one| label(**one).eq_ignore_ascii_case(wanted));
    found.copied().map(Some).ok_or_else(|| {
        let known: Vec<&str> = all.iter().map(|one| label(*one)).collect();
        format!("`{name}` must be one of: {}.", known.join(", "))
    })
}

pub(super) fn run(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let flag = |name: &str| arguments.get(name).and_then(Value::as_bool) == Some(true);
    if flag("back") {
        let count = workspace.remove_fakes();
        return done(match count {
            0 => "Nothing in the scene is fake 3D.".into(),
            count => format!(
                "{} show their models again. The pictures stay in the project.",
                counted(count, "object")
            ),
        });
    }
    if let Some(shown) = arguments.get("show").and_then(Value::as_bool) {
        workspace.show_fake_3d(shown);
        return done(format!(
            "The editor shows the scene {}. This changes nothing in the scene. In a game, \
             style.set_fake_3d does it.",
            if shown {
                "as fake 3D"
            } else {
                "with its models"
            }
        ));
    }
    workspace.plan_fake_scene()?;
    let look = one_of(arguments, "look", &FakeLook::ALL, FakeLook::label)?;
    let sharpness = one_of(arguments, "size", &Sharpness::ALL, Sharpness::label)?;
    let whole = workspace.fake_scene_mut().ok_or("There is no scene.")?;
    whole.set_look(look.unwrap_or(whole.look()));
    whole.sharpness = sharpness.unwrap_or(whole.sharpness);
    let choices = arguments.get("choices").and_then(Value::as_object);
    for (name, wanted) in choices.into_iter().flatten() {
        let wanted = wanted.as_str().unwrap_or_default();
        let choice = Choice::ALL
            .into_iter()
            .find(|choice| choice.label().eq_ignore_ascii_case(wanted));
        let choice = choice.ok_or_else(|| {
            format!("{name} can become `Fake 3D` or `Flat picture`, or it `Stays 3D`.")
        })?;
        let groups = whole.groups.iter_mut();
        let mut meant = groups
            .filter(|group| group.name.eq_ignore_ascii_case(name))
            .peekable();
        if meant.peek().is_none() {
            return Err(format!(
                "Nothing in the scene is called {name}. Call this with only_look to see the names."
            ));
        }
        meant.for_each(|group| group.choice = choice);
    }
    if !flag("only_look") {
        workspace.make_fake_scene(LONGEST)?;
    }
    let whole = workspace.fake_scene().ok_or("There is no scene.")?;
    let (fake, stay) = whole.counts();
    let mut said = match flag("only_look") {
        true => format!(
            "Nothing was changed yet. {} would become sprites, {stay} would stay 3D:\n",
            counted(fake, "object")
        ),
        false => format!(
            "{} show sprites now, {stay} stay 3D. They keep their scripts, physics and \
             animations. edit_undo brings the models back, and so does `back`.\n",
            counted(fake, "object")
        ),
    };
    for group in &whole.groups {
        let _ = write!(
            said,
            "  {} ({}, {:.1} m, {} triangles): {}",
            group.name,
            group.things.len(),
            group.meters,
            group.triangles,
            group.choice.label()
        );
        if let Some(why) = group.why.filter(|_| group.choice == group.usual) {
            let _ = write!(said, ". {why}");
        }
        said.push('\n');
    }
    let _ = writeln!(
        said,
        "The pictures take about {} MB on the graphics card. A smaller `size` or things that \
         stay 3D make that less.",
        whole.expected().div_ceil(1024 * 1024)
    );
    for problem in &whole.problems {
        let _ = writeln!(said, "Problem: {problem}");
    }
    done(said)
}
