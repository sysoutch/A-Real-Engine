//! Which shaders a game needed, to build them the next time before anything shows them.
//!
//! A graphics driver takes a tenth of a second for each shader that it has never seen, and a
//! level can bring hundreds. A game that brings a list of them along builds them on threads
//! while its menu is open.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use bevy_ecs::prelude::*;
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};

use super::own_shader::{fingerprint, Shader, ShaderProgram};
use super::pipelines::Key;
use super::shaders;

/// More than this comes from many versions of a game, whose old shaders nobody needs.
const MOST_SHADERS: usize = 500;
const MOST_USES: usize = 2000;

/// The programs that scripts brought, such as those of pages made with three.js, and every
/// way in which something was drawn with them or with the shaders of the engine. What came
/// last is first.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderList {
    /// Only the same shaders of the engine can be used in the same ways.
    engine: u64,
    /// With their marks, see [`ShaderProgram::mark`].
    shaders: VecDeque<(u64, Arc<ShaderProgram>)>,
    uses: VecDeque<Key>,
    /// What is in these two, because looking for it takes long.
    #[serde(skip)]
    known: (FxHashSet<u64>, FxHashSet<Key>),
}

impl Default for ShaderList {
    fn default() -> Self {
        Self {
            engine: engine(),
            shaders: VecDeque::new(),
            uses: VecDeque::new(),
            known: Default::default(),
        }
    }
}

impl ShaderList {
    /// Whether no script brought a shader. Those of the engine alone are ready soon enough.
    pub fn is_empty(&self) -> bool {
        self.shaders.is_empty()
    }

    /// Returns whether it is new.
    pub(super) fn add_shader(&mut self, mark: u64, program: &Arc<ShaderProgram>) -> bool {
        let is_new = self.known.0.insert(mark);
        if is_new {
            self.shaders.push_front((mark, program.clone()));
            if self.shaders.len() > MOST_SHADERS {
                let old = self.shaders.pop_back();
                old.map(|(mark, _)| self.known.0.remove(&mark));
            }
        }
        is_new
    }

    /// Returns whether it is new.
    pub(super) fn add_use(&mut self, key: Key) -> bool {
        let is_new = self.known.1.insert(key);
        if is_new {
            self.uses.push_front(key);
            if self.uses.len() > MOST_USES {
                let old = self.uses.pop_back();
                old.map(|key| self.known.1.remove(&key));
            }
        }
        is_new
    }

    /// Takes over what the other one has too, unless it is of another version of the engine.
    /// Returns whether that was anything new.
    pub fn add(&mut self, other: &Self) -> bool {
        if other.engine != self.engine {
            return false;
        }
        let mut is_new = false;
        // The last ones first, so that they keep their order.
        for (mark, program) in other.shaders.iter().rev() {
            is_new |= self.add_shader(*mark, program);
        }
        for key in other.uses.iter().rev() {
            is_new |= self.add_use(*key);
        }
        is_new
    }

    /// Reads and checks all shaders of a list from a file, on several threads. What the list
    /// says wrongly is taken out of it.
    pub fn check(&mut self) -> ShadersAhead {
        let read = std::mem::take(self);
        if read.engine != self.engine {
            return ShadersAhead::default();
        }
        let mut all = read.shaders;
        let threads = std::thread::available_parallelism().map_or(1, |all| all.get() / 2);
        let part = all.len().div_ceil(threads.clamp(1, 8)).max(1);
        let check = |programs: &[(u64, Arc<ShaderProgram>)]| -> Vec<(u64, Shader)> {
            let right = programs.iter().filter(|(mark, one)| *mark == one.mark());
            let shaders = right.map(|(mark, one)| (*mark, Shader::whole(one.clone())));
            shaders.filter(|(_, one)| one.problem.is_none()).collect()
        };
        let parts: Vec<_> = std::thread::scope(|scope| {
            let parts = all.make_contiguous().chunks(part);
            let running: Vec<_> = parts.map(|part| scope.spawn(move || check(part))).collect();
            let done = running.into_iter();
            done.filter_map(|one| one.join().ok()).collect()
        });
        let shaders: HashMap<u64, Shader> = parts.into_iter().flatten().collect();
        for (mark, program) in all.iter().rev() {
            if shaders.contains_key(mark) {
                self.add_shader(*mark, program);
            }
        }
        for key in read.uses.into_iter().rev() {
            let own = key.0.own();
            if own.is_none_or(|own| shaders.contains_key(&own)) {
                self.add_use(key);
            }
        }
        ShadersAhead {
            shaders: Arc::new(shaders),
            uses: self.uses.iter().copied().collect(),
        }
    }
}

/// Stands for the shaders of this version of the engine.
fn engine() -> u64 {
    fingerprint([
        env!("CARGO_PKG_VERSION"),
        shaders::ENGINE,
        shaders::PROGRAM,
        shaders::PROGRAM_PICTURE,
    ])
}

/// A [`ShaderList`] that was read. As a resource, the renderer builds it in the background.
#[derive(Resource, Clone)]
pub struct ShadersAhead {
    shaders: Arc<HashMap<u64, Shader>>,
    uses: Arc<[Key]>,
}

impl Default for ShadersAhead {
    fn default() -> Self {
        Self {
            shaders: Arc::default(),
            uses: Arc::new([]),
        }
    }
}

impl ShadersAhead {
    /// The shader of a program, which is checked already if it is in the list.
    pub fn shader(&self, program: ShaderProgram) -> Shader {
        match self.shaders.get(&program.mark()) {
            Some(shader) => shader.clone(),
            None => Shader::whole(Arc::new(program)),
        }
    }

    pub(super) fn of(&self, mark: u64) -> Option<&Shader> {
        self.shaders.get(&mark)
    }

    pub(super) fn uses(&self) -> &[Key] {
        &self.uses
    }

    pub(super) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.uses, &other.uses)
    }
}

/// With this resource, the renderer writes down what it needed so far.
#[derive(Resource, Debug, Default)]
pub struct UsedShaders {
    pub list: ShaderList,
    /// Grows whenever something new is in the list.
    pub changes: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::pipelines::Pipeline;

    fn program(color: &str) -> Arc<ShaderProgram> {
        Arc::new(ShaderProgram {
            code: format!(
                "struct GlueValues {{ slots: array<vec4<f32>, 1> }};\n\
                 fn page_corner() {{}}\n\
                 fn page_pixels() {{ page_pixel = vec4<f32>({color}); }}\n"
            ),
            ..ShaderProgram::default()
        })
    }

    fn list(colors: &[&str], uses: &[Key]) -> ShaderList {
        let mut list = ShaderList::default();
        for one in colors.iter().map(|color| program(color)) {
            list.add_shader(one.mark(), &one);
        }
        for key in uses {
            list.add_use(*key);
        }
        list
    }

    #[test]
    fn a_list_grows_with_what_is_new() {
        let one = list(&["1.0"], &[(Pipeline::Sky, true)]);
        let mut all = ShaderList::default();
        assert!(all.is_empty() && all.add(&one) && !all.add(&one));
        assert!(all.add(&list(&["0.5"], &[(Pipeline::Sky, false)])));
        assert_eq!((all.shaders.len(), all.uses.len()), (2, 2));

        let text = serde_json::to_string(&all).unwrap();
        let mut read: ShaderList = serde_json::from_str(&text).unwrap();
        assert_eq!(read.check().uses().len(), 2);
        assert!(!read.add(&all));
        // The engine draws in other ways after an update.
        read.engine ^= 1;
        assert!(!all.add(&read) && read.check().uses().is_empty() && read.is_empty());
    }

    #[test]
    fn what_is_wrong_is_left_out() {
        let good = program("1.0");
        let mut list = list(&["1.0", "nothing"], &[]);
        list.add_shader(7, &program("0.2"));
        let ahead = list.check();
        assert_eq!((ahead.shaders.len(), list.shaders.len()), (1, 1));
        let shader = ahead.shader((*good).clone());
        assert!(shader.problem.is_none() && shader.identity(3) == good.mark());
        let bad = (*program("nothing")).clone();
        assert!(ahead.shader(bad).problem.is_some());
    }

    #[test]
    fn old_ones_make_room() {
        let mut list = ShaderList::default();
        let one = program("1.0");
        for mark in 0..MOST_SHADERS as u64 + 3 {
            assert!(list.add_shader(mark, &one));
        }
        assert_eq!(list.shaders.len(), MOST_SHADERS);
        assert!(list.add_shader(0, &one) && !list.add_shader(9, &one));
    }
}
