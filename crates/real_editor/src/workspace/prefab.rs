//! Editing a prefab's own file. The prefab takes the place of the scene as the
//! document, so everything that works on a scene works on it too. What was
//! open before waits below it, just as it was.

use super::*;

/// A prefab that is open for editing.
pub struct Opened {
    pub name: String,
    /// The object that everything else is inside of. Copies are made of it.
    root: Id,
    /// How many objects of the scene show this prefab.
    pub copies: usize,
    before: Before,
}

/// What was open before a prefab was: the scene, or the prefab around it.
struct Before {
    document: Document,
    committed: Document,
    saved: Document,
    undo: Vec<Document>,
    redo: Vec<Document>,
    selection: Vec<Id>,
    material: Option<String>,
    camera: EditorCamera,
    filter: String,
    /// The game view was in front of the scene view.
    in_game: bool,
}

impl Before {
    fn documents(&mut self) -> impl Iterator<Item = &mut Document> {
        let now = [&mut self.document, &mut self.committed, &mut self.saved];
        now.into_iter().chain(&mut self.undo).chain(&mut self.redo)
    }
}

/// What saving a prefab came to, for those who made it.
#[derive(Debug, Default)]
pub struct Copy {
    pub id: Id,
    /// The components it has of its own instead of the prefab's.
    pub own: Vec<String>,
}

/// Everything of a prefab hangs below its first entity when it is used, so
/// it is shown like that as well.
fn as_tree(mut scene: Scene, name: &str) -> Result<Scene, String> {
    if scene.entities.is_empty() {
        scene.entities.push(real_scene::SceneEntity {
            name: Some(file_label(name)),
            ..Default::default()
        });
    }
    if scene.entities[0].parent.is_some() {
        return Err(format!(
            "{name} cannot be edited, because its first object is inside of another one"
        ));
    }
    for entity in &mut scene.entities[1..] {
        entity.parent = entity.parent.or(Some(0));
    }
    Ok(scene)
}

/// A prefab as a document, with the materials of the one before it. It has no
/// sky of its own, so it stands in front of a calm and rather dark one, where
/// bright and dark things can be told apart.
fn on_stage(scene: &Scene, before: &Document) -> Document {
    let mut document = Document::from_scene(scene, before.materials.clone());
    document.grounds = before.grounds.clone();
    document.levels = before.levels.clone();
    let mut stage = Environment {
        sky: srgb(0.2, 0.23, 0.3),
        horizon: srgb(0.3, 0.34, 0.42),
        ambient: 1.6,
        fog_density: 0.0,
        ..Environment::default()
    };
    stage.skybox.clouds = 0.0;
    document.environment = Arc::new(stage);
    document
}

impl Workspace {
    /// The prefab that is being edited, if one is.
    pub fn prefab(&self) -> Option<&Opened> {
        self.opened.last()
    }

    /// The file that is being edited: a scene or a prefab.
    pub fn open_name(&self) -> &str {
        self.prefab().map_or(&self.scene_name, |open| &open.name)
    }

    /// The names of everything that is open, from the scene inwards.
    pub fn open_names(&self) -> Vec<String> {
        let prefabs = self.opened.iter().map(|open| open.name.clone());
        std::iter::once(self.scene_name.clone())
            .chain(prefabs)
            .collect()
    }

    /// The object at the top of the prefab that is being edited.
    pub fn is_root(&self, id: Id) -> bool {
        self.prefab().is_some_and(|open| open.root == id)
    }

    /// Whether anything that is open has unsaved changes, the scene that waits
    /// below a prefab included.
    pub fn is_any_changed(&self) -> bool {
        self.is_changed()
            || self
                .opened
                .iter()
                .any(|open| !open.before.document.is_same(&open.before.saved))
    }

    /// The scene itself, also while a prefab is being edited.
    pub(super) fn scene_document(&self) -> &Document {
        let first = self.opened.first();
        first.map_or(&self.document, |open| &open.before.document)
    }

    /// Every state of the documents that wait below a prefab.
    pub(super) fn waiting(&mut self) -> impl Iterator<Item = &mut Document> {
        let opened = self.opened.iter_mut();
        opened.flat_map(|open| open.before.documents())
    }

    fn count_copies(&self, name: &str) -> usize {
        let prefabs = self.live.app.world.resource::<Prefabs>();
        let document = self.scene_document();
        let mut known: HashMap<&str, bool> = HashMap::new();
        let ids = document.ids().iter();
        let used = ids.filter_map(|&id| document.get(id)?.prefab.as_deref());
        used.filter(|used| {
            let shows = || *used == name || prefabs.contains(used, name);
            *known.entry(used).or_insert_with(shows)
        })
        .count()
    }

    /// Why a prefab cannot be put into what is being edited: it would contain
    /// itself. `None` if it can be.
    pub fn refusal(&self, prefab: &str) -> Option<String> {
        let prefabs = self.live.app.world.resource::<Prefabs>();
        let current = self.prefab()?;
        // The one being edited comes first, for the plainest reason.
        self.opened.iter().rev().find_map(|open| {
            let (inner, outer) = (file_label(&open.name), file_label(prefab));
            if current.name == prefab {
                Some(format!("The prefab {inner} cannot be put into itself"))
            } else if prefabs.contains(prefab, &open.name) {
                Some(format!(
                    "The prefab {outer} contains {inner}, so it cannot be put into it: \
                     {inner} would contain itself"
                ))
            } else if open.name == prefab {
                let current = file_label(&current.name);
                Some(format!(
                    "The prefab {outer} is being edited too, and waits for {current}. Go back \
                     and close {outer} before it is put into {current}"
                ))
            } else {
                None
            }
        })
    }

    /// Shows a prefab instead of the scene, so that its own objects can be
    /// changed. The scene waits as it is, with unsaved changes and undo.
    pub fn open_prefab(&mut self, name: &str) -> Result<(), String> {
        if self.play.is_some() {
            return Err("Stop the game to edit a prefab".into());
        }
        if AssetKind::of(name) != Some(AssetKind::Prefab) {
            return Err(format!(
                "{name} is not a prefab. Models are changed in a modeling program"
            ));
        }
        if self.prefab().is_some_and(|open| open.name == name) {
            return Ok(());
        }
        if self.opened.iter().any(|open| open.name == name) {
            return Err(format!(
                "{name} is open already. Go back to it to change it"
            ));
        }
        self.refresh();
        let prefabs = &self.live.app.world.resource::<Prefabs>().0;
        let scene = prefabs
            .get(name)
            .cloned()
            .ok_or_else(|| format!("{name} could not be read, see the console"))?;
        let scene = as_tree(scene, name)?;
        self.commit();
        let document = on_stage(&scene, &self.document);
        let root = document.ids()[0];
        let copies = self.count_copies(name);
        let before = Before {
            document: std::mem::replace(&mut self.document, document.clone()),
            committed: std::mem::replace(&mut self.committed, document.clone()),
            saved: std::mem::replace(&mut self.saved, document),
            undo: std::mem::take(&mut self.undo),
            redo: std::mem::take(&mut self.redo),
            selection: std::mem::take(&mut self.selection),
            material: self.material.take(),
            camera: self.camera.clone(),
            filter: std::mem::take(&mut self.filter),
            in_game: match self.show {
                // About to come to the front.
                Some(Tab::Game) => true,
                Some(Tab::Scene) => false,
                _ => self.views[0].size.0 == 0 && self.views[1].size.0 > 0,
            },
        };
        self.opened.push(Opened {
            name: name.into(),
            root,
            copies,
            before,
        });
        self.let_go();
        self.renew_recovery();

        self.live.follow(&self.document);
        real_terrain::refresh(&mut self.live.app.world, None);
        real_paths::refresh(&mut self.live.app.world);
        real_tiles::refresh(&mut self.live.app.world);
        self.live.app.update_transforms();
        let two_d = self.camera.two_d;
        self.camera = EditorCamera::default();
        self.camera.two_d = two_d;
        let all = self.document.ids().to_vec();
        self.look_at_objects(&all);
        self.selection = vec![root];
        self.show = Some(match self.is_interface(root) {
            true => Tab::Game,
            false => Tab::Scene,
        });
        Ok(())
    }

    /// Goes back to what was open before the prefab. Its unsaved changes are
    /// lost.
    pub fn close_prefab(&mut self) {
        let Some(Opened { before, .. }) = self.opened.pop() else {
            return;
        };
        self.document = before.document;
        self.committed = before.committed;
        self.saved = before.saved;
        self.undo = before.undo;
        self.redo = before.redo;
        self.selection = before.selection;
        self.material = before.material;
        self.camera = before.camera;
        self.filter = before.filter;
        self.show = Some(match before.in_game {
            true => Tab::Game,
            false => Tab::Scene,
        });
        self.let_go();
        self.renew_recovery();
        self.live.follow(&self.document);
        real_terrain::refresh(&mut self.live.app.world, None);
        real_paths::refresh(&mut self.live.app.world);
        real_tiles::refresh(&mut self.live.app.world);
        self.live.app.update_transforms();
    }

    /// Nothing is held or typed any more when other objects are shown.
    fn let_go(&mut self) {
        self.gizmo.release();
        self.element_drag = None;
        self.rename = None;
    }

    /// Keeps a prefab in one piece: its first object stays, and everything
    /// else is inside of it.
    pub(super) fn settle(&mut self) {
        let Some(root) = self.prefab().map(|open| open.root) else {
            return;
        };
        match self.document.get(root) {
            Some(node) if node.parent.is_none() => self.document.gather_below(root),
            _ => {
                self.document = self.committed.clone();
                self.say(WHOLE);
            }
        }
    }

    /// Whether the object at the top of a prefab is among these. Says so,
    /// because it can be neither removed nor copied.
    pub(super) fn keeps_root(&mut self, ids: &[Id]) -> bool {
        let keeps = ids.iter().any(|&id| self.is_root(id));
        if keeps {
            self.say(WHOLE);
        }
        keeps
    }

    /// Writes the prefab's file, and the materials that were changed with it.
    pub(super) fn save_prefab(&mut self, name: &str) -> Result<(), String> {
        let ids = self.document.ids().iter();
        let used = ids.filter_map(|&id| self.document.get(id)?.prefab.as_deref());
        if let Some(problem) = used.filter_map(|used| self.refusal(used)).next() {
            return Err(problem);
        }
        let root = self.prefab().map(|open| open.root).ok_or("it is closed")?;
        let scene = self.document.to_scene(Some(&[root]));
        let text = scene.to_ron().map_err(|error| error.to_string())?;
        let materials = self.write_materials(&text)?;
        let grounds = self.write_grounds(&text)?;
        let levels = self.write_levels(&text)?;
        self.project.write(name, &text)?;

        // What is in a file now is no unsaved change of the scene any more,
        // and nothing its undo should take back.
        for material in materials {
            let file = self.document.materials[&material].clone();
            for document in self.waiting() {
                document.materials.insert(material.clone(), file.clone());
            }
        }
        for name in grounds {
            let ground = self.document.grounds[&name].clone();
            for document in self.waiting() {
                document.grounds.insert(name.clone(), ground.clone());
            }
        }
        let own = self.document.levels.clone();
        for document in self.waiting() {
            levels
                .iter()
                .for_each(|name| document.levels.take(name, &own));
        }
        let world = &mut self.live.app.world;
        let mut prefabs = world.resource_mut::<Prefabs>();
        prefabs.0.insert(name.into(), scene);
        // Pictures of prefabs that have this one inside are out of date too.
        let around: Vec<String> = prefabs
            .0
            .keys()
            .filter(|outer| prefabs.contains(outer, name))
            .cloned()
            .collect();
        self.thumbs.outdated(&around);
        self.live.forget_prefab(name);
        let copies = self.count_copies(name);
        if let Some(open) = self.opened.last_mut() {
            open.copies = copies;
        }
        Ok(())
    }

    /// The objects made from a prefab, and what they have of their own.
    pub fn copies_of(&self, prefab: &str) -> Vec<Copy> {
        let prefabs = &self.live.app.world.resource::<Prefabs>().0;
        let first = prefabs.get(prefab).and_then(|scene| scene.entities.first());
        let ids = self.document.ids().iter();
        let copy = |&id: &Id| {
            let node = self.document.get(id)?;
            if node.prefab.as_deref() != Some(prefab) {
                return None;
            }
            let own = node.components.keys().filter(|name| {
                let brought = first.is_some_and(|first| first.components.contains_key(*name));
                *name != "Transform" && brought
            });
            Some(Copy {
                id,
                own: own.cloned().collect(),
            })
        };
        ids.filter_map(copy).collect()
    }

    /// The prefabs with unsaved work, for the recovery file.
    pub(super) fn open_prefabs(&self) -> Vec<(String, Scene)> {
        let inner = self.opened.iter().skip(1).map(|open| &open.before.document);
        let documents = inner.chain(std::iter::once(&self.document));
        let opened = self.opened.iter().zip(documents);
        opened
            .map(|(open, document)| (open.name.clone(), document.to_scene(Some(&[open.root]))))
            .collect()
    }

    /// Opens a prefab as it was when the editor kept a copy of it.
    pub(super) fn recover_prefab(&mut self, name: &str, scene: Scene) -> Result<(), String> {
        let scene = as_tree(scene, name)?;
        self.open_prefab(name)?;
        self.document = on_stage(&scene, &self.document);
        self.committed = self.document.clone();
        let root = self.document.ids()[0];
        if let Some(open) = self.opened.last_mut() {
            open.root = root;
        }
        self.selection = vec![root];
        Ok(())
    }
}

/// What is said when the first object of a prefab should go.
const WHOLE: &str = "The first object is the prefab itself. Change what is inside of it";
