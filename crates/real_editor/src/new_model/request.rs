//! What is copied for an assistant.

use std::fmt::Write;

use super::{target, Asked, NewModel, Way, DETAILS};
use crate::urage::Form;
use crate::workspace::{file_label, Workspace};

/// Rounds of building and comparing that a good model needs at least.
const ROUNDS: &str = "at least three rounds";

fn text(form: &Form, new: &NewModel, file: &str, picture: Option<&str>) -> String {
    let name = file_label(file);
    let mut text = String::from(
        "Build a 3D model for my game in the open editor of A Real Engine. Use the tool \
         model_build of the MCP server real-engine, and read the real-engine skill of the project \
         first.\n",
    );
    let _ = write!(text, "\nName: {name}");
    let about = form.about.trim();
    if !about.is_empty() {
        let _ = write!(text, "\nWhat it is: {about}");
    }
    if let Some(picture) = picture {
        let _ = write!(text, "\nPicture: {picture} in the folder of the project");
    }
    let _ = match new.height > 0.0 {
        true => write!(text, "\nHeight: {:.2} m", new.height),
        false => write!(text, "\nHeight: like the real one, in meters"),
    };
    let (_, _, triangles) = DETAILS[new.detail.min(DETAILS.len() - 1)];
    let _ = write!(text, "\nDetail: about {triangles} triangles");
    let moves = new.moves.trim();
    if !moves.is_empty() {
        let _ = write!(
            text,
            "\nMoves by itself: {moves}. Make a group of each, with its hinge or axle."
        );
    }
    let first = match picture {
        Some(_) => {
            "Look at the picture. Note its outline, its proportions and its colors, and what is \
             hidden behind"
        }
        None => {
            "Think of how it looks from all sides: its outline, proportions, materials and colors"
        }
    };
    let compared = match picture {
        Some(_) => "with the picture, which is shown next to it",
        None => "with what was asked for",
    };
    let given = match picture {
        Some(picture) => format!(", `picture`: \"{picture}\""),
        None => String::new(),
    };
    let _ = write!(
        text,
        "\n\n1. {first}.\n\
         2. Call model_build with `model`: \"{name}\"{given} and its parts, the large ones first.\n\
         3. Compare the answer {compared}. Name what is off, and correct it with `change`. Do \
         {ROUNDS}: first proportions, then shapes, then small parts and colors.\n\
         4. Look at it from close with `turn` and `tilt`, and once with `low_poly`.\n\
         5. Say what you built and what differs. Do not put it into the scene, I do that.\n"
    );
    text
}

impl Workspace {
    /// Why an assistant cannot be asked like this.
    pub fn check_request(&self) -> Result<(), String> {
        let form = &self.urage.form;
        if form.about.trim().is_empty() && form.picture.is_none() {
            return Err("Say what it is, or choose a picture.".into());
        }
        let file = target(self);
        if real_runtime::low_poly_name(&file).is_none() {
            return Err("Names that end in _low are for low-poly versions.".into());
        }
        if !form.replace && self.project.path(&file).exists() {
            return Err(format!("There already is {file}."));
        }
        Ok(())
    }

    /// Keeps the picture in the project and gives the request.
    pub fn ask_assistant(&mut self) -> Result<String, String> {
        self.check_request()?;
        let file = target(self);
        let picture = match &self.urage.form.picture {
            Some((_, png)) => Some(self.keep_reference(&file_label(&file), png)?),
            None => None,
        };
        let text = text(&self.urage.form, &self.new_model, &file, picture.as_deref());
        self.new_model.asked = Some(Asked {
            file,
            text: text.clone(),
            rounds: 0,
            seen: false,
        });
        self.say("Copied. Paste it to your assistant");
        Ok(text)
    }

    /// Has URage Now paint a picture from the words.
    pub fn paint_for_assistant(&mut self) {
        let form = &mut self.urage.form;
        let before = (form.from_words, form.look_first, form.replace);
        // Only the picture is made, so nothing is written over.
        (form.from_words, form.look_first, form.replace) = (true, true, true);
        let painted = self.make_model();
        let form = &mut self.urage.form;
        (form.from_words, form.look_first, form.replace) = before;
        form.from_words = true;
        match painted {
            Ok(()) => {
                self.new_model.paints = true;
                self.new_model.way = Way::Urage;
            }
            Err(problem) => self.urage.problem = Some(problem),
        }
    }

    /// Takes the picture that URage Now painted for the request.
    pub fn use_painted(&mut self) {
        let painted = self.urage.picture().map(<[u8]>::to_vec);
        if let Some(png) = painted {
            self.urage.form.picture = Some(("painted.png".into(), png));
            self.urage.renew_picture();
        }
        self.urage.change();
        self.new_model.paints = false;
        self.new_model.asked = None;
        self.new_model.way = Way::Assistant;
    }

    pub fn set_up_assistant(&mut self) {
        match crate::assistant::set_up(&self.project.folder) {
            Ok(written) => self.say(written.summary()),
            Err(problem) => {
                log::error!("{problem}");
                self.say("Could not set up the assistant, see the console");
            }
        }
    }
}
