//! Tools for models that URage Now makes.

use std::fmt::Write;
use std::io::Cursor;
use std::time::{Duration, Instant};

use real_runtime::{low_poly_name, AssetKind};
use serde_json::Value;

use super::tools::{done, need, text, whole, Answer, Context};
use super::Outcome;
use crate::urage::{Form, Phase, Step};
use crate::workspace::Workspace;

/// How long to wait for a program that is not known to be there yet.
const LOOK: Duration = Duration::from_secs(4);
/// The picture is only to be recognized.
const WIDEST: u32 = 512;

/// Looks whether URage Now is there, if it did not answer before.
fn find_it(workspace: &mut Workspace) -> Result<(), String> {
    let start = Instant::now();
    if !workspace.urage.answers {
        workspace.urage.look_again();
    }
    while !workspace.urage.answers && !workspace.urage.is_working() {
        workspace.follow_urage(None);
        if start.elapsed() > LOOK || (!workspace.urage.is_looking() && !workspace.urage.answers) {
            return Err(format!(
                "URage Now does not answer at {}. Ask the user to start it on this computer. \
                 Without it, models can be imported, or built from simple shapes.",
                workspace.urage.address
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

pub(super) fn start(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let name = need(arguments, "name")?;
    find_it(workspace)?;
    workspace.follow_urage(None);
    if workspace.urage.is_working() {
        return Err(
            "A model is still being made, and there is only one at a time. See \
             model_generate_status."
                .into(),
        );
    }
    if workspace.urage.phase == Phase::Look {
        return Err(
            "The user is just asked whether the picture for another model is right. Ask them \
             first, or go on with that one: model_generate_status with `again`."
                .into(),
        );
    }
    let about = text(arguments, "about").unwrap_or_default();
    let faces = whole(arguments, "faces").unwrap_or(6000);
    let before = std::mem::replace(
        &mut workspace.urage.form,
        Form {
            from_words: true,
            about: about.into(),
            name: name.into(),
            faces,
            low_faces: whole(arguments, "low_faces").unwrap_or((faces / 10).max(200)),
            look_first: false,
            replace: arguments.get("replace").and_then(Value::as_bool) == Some(true),
            ..Default::default()
        },
    );
    if let Some(picture) = text(arguments, "picture") {
        workspace.refresh();
        workspace.choose_picture(picture);
    }
    let chosen = match workspace.urage.problem.take() {
        Some(problem) => Err(problem),
        None if about.is_empty() && workspace.urage.form.from_words => {
            Err("Say what it is in `about`, or give a `picture`.".into())
        }
        None => workspace.make_model(),
    };
    if let Err(problem) = chosen {
        // What the user typed is theirs.
        workspace.urage.form = before;
        return Err(problem);
    }
    let mut said = format!(
        "URage Now makes {}. It takes several minutes; call model_generate_status now and then.",
        workspace.urage.form.chosen_name()
    );
    if workspace.urage.form.is_terrain() {
        said += " This sounds like ground or a landscape, which does not become a good model: \
                 cancel it and use world_build if it is.";
    }
    done(said)
}

pub(super) fn status(context: &mut Context, arguments: &Value) -> Answer {
    let is_set = |name: &str| arguments.get(name).and_then(Value::as_bool) == Some(true);
    let workspace = context.workspace()?;
    workspace.follow_urage(None);
    if is_set("cancel") {
        if !workspace.urage.is_working() {
            return done("Nothing is being made.");
        }
        workspace.urage.stop();
        return done("It is given up. A step that has begun may come to its end first.");
    }
    if is_set("again") {
        if !matches!(workspace.urage.phase, Phase::Failed(..) | Phase::Look) {
            return Err("There is nothing to go on with.".into());
        }
        find_it(workspace)?;
        workspace.go_on(false)?;
    }
    let urage = &workspace.urage;
    let mut said = match &urage.phase {
        Phase::Form => return done("Nothing is being made. model_generate begins."),
        Phase::Look => "The picture is ready and the user is asked whether it is right.".into(),
        Phase::Failed(step, problem) => {
            return Err(format!(
                "{} failed: {problem} Call this with `again` to go on from there.",
                step.label()
            ))
        }
        Phase::Done(file) => {
            let low = low_poly_name(file).unwrap_or_default();
            format!(
                "Finished: {file} and {low} are in the project. Look at the model with \
                 objects_create and view_picture; sprite_set makes pictures of it for a 2D game."
            )
        }
        Phase::Working if urage.is_stopping() => "It is being given up.".into(),
        Phase::Working if urage.waiting => {
            "URage Now still works on something else. It goes on after that.".into()
        }
        Phase::Working => {
            let mut said = format!(
                "Step {} of 4, {}: {} seconds so far",
                urage.step as usize + 1,
                urage.step.label(),
                urage.since.elapsed().as_secs()
            );
            if let Some(usual) = urage.usual[urage.step as usize] {
                let _ = write!(said, ", usually about {usual:.0}");
            }
            said + "."
        }
    };
    if let Phase::Done(file) = &urage.phase {
        let shape = workspace.assets.contains(&(AssetKind::Model, file.clone()));
        if !shape {
            said += " It was moved or deleted since.";
        }
    }
    let picture = urage.picture().filter(|_| urage.has(Step::Picture));
    let small = picture.and_then(|picture| {
        let picture = image::load_from_memory(picture).ok()?;
        let mut png = Cursor::new(Vec::new());
        let small = picture.thumbnail(WIDEST, WIDEST);
        small.write_to(&mut png, image::ImageFormat::Png).ok()?;
        Some(png.into_inner())
    });
    match small {
        Some(png) => Ok(Outcome::Shown(png, said)),
        None => done(said),
    }
}
