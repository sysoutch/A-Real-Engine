//! Cleans up models and objects that were put together from parts: the faces
//! that nobody can see go away, and what has the same material becomes one mesh.

mod plan;
#[cfg(test)]
mod tests;
mod window;

use std::collections::BTreeMap;
use std::sync::Arc;

use real_engine::background::{Task, Worker};
use real_engine::clean::{CleanUp, Report};
use real_engine::prelude::*;
use real_runtime::{AssetKind, PREFAB_END};
use real_scene::{Prefabs, Scene, SceneEntity, VERSION};

use crate::document::{Document, Id, Node};
use crate::workspace::{file_label, safe_name, Dialog, Workspace};
use plan::{Cleaned, Mention, Plan};
pub use window::show;

/// What is cleaned up.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// Objects of what is open, which become one.
    Objects(Vec<Id>),
    /// A model or prefab, which gets a clean version next to it.
    File(String),
}

/// How to do it, and what happens with the result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choices {
    pub options: CleanUp,
    /// Objects: save what they were as a prefab. Files: also make the objects
    /// of this scene from the clean version.
    pub also: bool,
}

/// Something that is ready to be cleaned up.
pub struct Subject {
    pub target: Target,
    pub name: String,
    /// For objects: how the document is with all of them in the last one.
    gathered: Option<(Document, Id)>,
    scene: Scene,
    mentions: Vec<Mention>,
}

/// The work for one set of options.
struct Work {
    plan: Arc<Plan>,
    options: CleanUp,
    cleaned: Option<Cleaned>,
}

impl Task for Work {
    fn step(&mut self) -> bool {
        self.cleaned = Some(self.plan.clean(&self.options));
        true
    }
}

/// What the window works on.
pub struct Cleaning {
    pub subject: Subject,
    pub choices: Choices,
    plan: Result<Arc<Plan>, String>,
    worker: Worker<Work>,
    /// The options that the thread works on or worked on last.
    asked: Option<CleanUp>,
    /// What came out, by the options it was made with.
    ready: Option<(CleanUp, Result<Cleaned, String>)>,
    problem: Option<String>,
}

/// What was written.
pub struct Written {
    /// The model file with the meshes.
    pub meshes: String,
    /// The clean prefab, or the one that keeps the original objects.
    pub prefab: Option<String>,
    /// The object that took the place of the others.
    pub object: Option<Id>,
    /// How many objects are made from the clean version now.
    pub replaced: usize,
}

impl Cleaning {
    fn new(subject: Subject, world: &World) -> Self {
        let mut cleaning = Self {
            subject,
            choices: Choices {
                options: CleanUp::light(),
                also: true,
            },
            plan: Err(String::new()),
            worker: Worker::default(),
            asked: None,
            ready: None,
            problem: None,
        };
        cleaning.renew(world);
        cleaning
    }

    fn renew(&mut self, world: &World) {
        let join = self.choices.options.join;
        self.plan = self.subject.plan(world, join).map(Arc::new);
    }

    /// Starts the work for the options that are chosen now, and takes what is
    /// finished.
    fn follow(&mut self, world: &World) {
        let options = self.choices.options;
        for done in self.worker.collect(0.0) {
            let problem = "Something in these meshes is damaged.";
            let cleaned = done.task.cleaned.filter(|_| !done.broken);
            self.ready = Some((done.task.options, cleaned.ok_or(problem.into())));
        }
        if self.worker.waiting() > 0 || self.asked == Some(options) {
            return;
        }
        if self.asked.is_some_and(|asked| asked.join != options.join) {
            self.renew(world);
        }
        if let Ok(plan) = &self.plan {
            self.asked = Some(options);
            self.worker.add(Work {
                plan: plan.clone(),
                options,
                cleaned: None,
            });
        }
    }

    /// The result, once it is there for the options that are chosen now.
    fn result(&self) -> Option<&Result<Cleaned, String>> {
        let (options, result) = self.ready.as_ref()?;
        (*options == self.choices.options).then_some(result)
    }

    /// Nothing is left to wait for.
    pub fn is_settled(&self) -> bool {
        self.plan.is_err() || self.result().is_some()
    }
}

impl Subject {
    pub fn plan(&self, world: &World, join: bool) -> Result<Plan, String> {
        plan::plan(&self.scene, world, &self.mentions, join)
    }
}

/// Numbers that are easy to read: 12 345.
pub fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(' ');
        }
        text.push(digit);
    }
    text
}

/// What was done, in one line.
pub fn in_short(report: &Report) -> String {
    let (before, after) = (report.before, report.after);
    format!(
        "{} to {} triangles, {} to {} vertices, {} to {} draw calls",
        grouped(before.triangles),
        grouped(after.triangles),
        grouped(before.vertices),
        grouped(after.vertices),
        before.draws,
        after.draws,
    )
}

impl Workspace {
    /// Opens the window that cleans something up.
    pub fn open_clean_up(&mut self, target: Target) {
        self.refresh();
        match self.to_clean(target) {
            Ok(subject) => {
                let cleaning = Cleaning::new(subject, &self.live.app.world);
                self.dialog = Some(Dialog::CleanUp(Box::new(cleaning)));
            }
            Err(problem) => self.say(problem),
        }
    }

    /// Collects what belongs to a target.
    pub fn to_clean(&self, target: Target) -> Result<Subject, String> {
        let mut mentions = Vec::new();
        for (kind, name) in &self.assets {
            if *kind == AssetKind::Script {
                let text = std::fs::read_to_string(self.project.path(name)).unwrap_or_default();
                mentions.push(Mention {
                    text,
                    by: name.clone(),
                });
            }
        }
        match &target {
            Target::File(name) => {
                let prefabs = &self.live.app.world.resource::<Prefabs>().0;
                if !prefabs.contains_key(name) {
                    return Err(format!("{name} could not be read, see the console"));
                }
                Ok(Subject {
                    name: file_label(name),
                    gathered: None,
                    // Opened up, so that the file itself is not a part of it.
                    scene: Scene {
                        version: VERSION,
                        environment: None,
                        entities: vec![SceneEntity {
                            prefab: Some(name.clone()),
                            ..Default::default()
                        }],
                    },
                    mentions,
                    target,
                })
            }
            Target::Objects(ids) => {
                let mut document = self.document.clone();
                let tops = document.topmost(ids);
                let last = *tops.last().ok_or("Choose an object first.")?;
                let main = document.get(last).cloned().ok_or("The object is gone.")?;
                let root = match tops.len() {
                    1 => last,
                    _ => {
                        let mut node = Node {
                            name: format!("{} and more", main.name),
                            parent: main.parent,
                            ..Default::default()
                        };
                        node.set_transform(&Transform::from_translation(
                            main.transform().unwrap_or_default().translation,
                        ));
                        let root = document.add(node);
                        document.reparent(&tops, Some(root), None);
                        root
                    }
                };
                let name = document.get(root).map(|node| node.name.clone());
                Ok(Subject {
                    name: name.unwrap_or_default(),
                    scene: document.to_scene(Some(&[root])),
                    gathered: Some((document, root)),
                    mentions,
                    target,
                })
            }
        }
    }

    /// Writes what came out into the project, and uses it. The files that it
    /// was made from stay as they are, and for objects undo brings them back.
    pub fn use_cleaned(
        &mut self,
        subject: &Subject,
        plan: &Plan,
        cleaned: &Cleaned,
        also: bool,
    ) -> Result<Written, String> {
        let base = safe_name(&subject.name, "model");
        let meshes = self.free_name("models", &format!("{base} clean"), ".glb");
        let file = plan.file(cleaned, &self.live.app.world)?;
        let scene = plan.scene(cleaned, &meshes)?;
        let mut written = Written {
            meshes: meshes.clone(),
            prefab: None,
            object: None,
            replaced: 0,
        };
        match (&subject.target, &subject.gathered) {
            (Target::Objects(_), Some((document, root))) => {
                if also {
                    let mut original = subject.scene.clone();
                    if let Some(first) = original.entities.first_mut() {
                        first.components.remove("Transform");
                    }
                    let name = format!("{base} original");
                    written.prefab = Some(self.write_prefab(&name, &original)?);
                }
                self.project.write(&meshes, file)?;
                self.refresh();
                let mut materials = std::mem::take(&mut self.document.materials);
                self.document = document.clone();
                std::mem::swap(&mut self.document.materials, &mut materials);
                self.put_in_place(*root, scene);
                self.selection = vec![*root];
                self.material = None;
                written.object = Some(*root);
                self.commit();
            }
            (Target::File(old), _) => {
                self.project.write(&meshes, file)?;
                self.refresh();
                let name = self.write_prefab(&format!("{base} clean"), &scene)?;
                self.refresh();
                if also && self.play.is_none() {
                    written.replaced = self.replace_all(old, &name);
                }
                self.content.folder = Some(AssetKind::Prefab);
                self.content.picked = Some(name.clone());
                self.content.search.clear();
                written.prefab = Some(name);
            }
            _ => return Err("The objects are gone.".into()),
        }
        self.renew_thumbs();
        let line = format!("{}: {}", subject.name, in_short(&cleaned.full));
        log::info!("cleaned up {line}. The meshes are in {meshes}");
        self.say(format!("Cleaned up {line}"));
        Ok(written)
    }

    fn write_prefab(&mut self, base: &str, scene: &Scene) -> Result<String, String> {
        let name = self.free_name("prefabs", base, PREFAB_END);
        let text = scene.to_ron().map_err(|error| error.to_string())?;
        self.project.write(&name, &text)?;
        Ok(name)
    }

    /// Makes an object and what is in it into the first entity of a scene and
    /// what is in that.
    fn put_in_place(&mut self, root: Id, mut scene: Scene) {
        let inner = self.document.tree().remove(&Some(root)).unwrap_or_default();
        self.document.remove(&inner);
        let first = scene.entities.remove(0);
        for entity in &mut scene.entities {
            entity.parent = entity.parent.and_then(|parent| parent.checked_sub(1));
        }
        self.document.insert(&scene, Some(root));
        self.document.edit(root, |node| {
            node.prefab = first.prefab;
            node.components = first.components;
        });
    }

    /// The objects of what is open that are made from this file.
    pub fn made_from(&self, file: &str) -> Vec<Id> {
        let is_one = |id: &Id| {
            let node = self.document.get(*id);
            node.is_some_and(|node| node.prefab.as_deref() == Some(file))
        };
        self.document.ids().iter().copied().filter(is_one).collect()
    }

    fn replace_all(&mut self, old: &str, new: &str) -> usize {
        let all = self.made_from(old);
        let replaced = self.replace(&all, new);
        self.commit();
        replaced.map_or(0, |_| all.len())
    }
}

/// Counts why parts stay, for a list that is not too long.
fn reasons(stays: &[(String, String)]) -> Vec<(String, Vec<&str>)> {
    let mut all: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (name, why) in stays {
        all.entry(why).or_default().push(name);
    }
    let all = all.into_iter();
    all.map(|(why, names)| (why.to_string(), names)).collect()
}
