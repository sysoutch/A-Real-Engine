//! What scripts can do. Every language offers the same table of functions.

use std::fmt::Write;
use std::sync::Arc;

use real_engine::prelude::*;

use crate::data::{Args, Data};

pub(crate) type Run = dyn Fn(&mut World, &[Data]) -> Result<Data, String> + Send + Sync;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Called as `name(…)`, where the name may have a group: `input.key(…)`.
    Function,
    /// Called on an object. The object is the first value.
    Method,
    /// Reads a property of an object.
    Get,
    /// Writes a property of an object.
    Set,
}

#[derive(Clone)]
pub struct Item {
    pub name: &'static str,
    pub kind: Kind,
    pub parameters: &'static str,
    pub help: &'static str,
    pub run: Arc<Run>,
}

/// Add functions here before the first frame to offer them to scripts.
#[derive(Resource, Clone, Default)]
pub struct ScriptApi {
    items: Vec<Item>,
}

fn on_object(
    world: &mut World,
    values: &[Data],
    run: impl FnOnce(&mut World, Entity, Args) -> Result<Data, String>,
) -> Result<Data, String> {
    let Some((Data::Entity(entity), rest)) = values.split_first() else {
        return Err("call this on an object, with a colon: object:name()".into());
    };
    if world.get_entity(*entity).is_err() {
        return Err("this object no longer exists".into());
    }
    run(world, *entity, Args(rest))
}

impl ScriptApi {
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    fn add(
        &mut self,
        (name, kind): (&'static str, Kind),
        parameters: &'static str,
        help: &'static str,
        run: impl Fn(&mut World, &[Data]) -> Result<Data, String> + Send + Sync + 'static,
    ) {
        self.items
            .retain(|item| (item.name, item.kind) != (name, kind));
        self.items.push(Item {
            name,
            kind,
            parameters,
            help,
            run: Arc::new(run),
        });
    }

    pub fn function<R: Into<Data>>(
        &mut self,
        name: &'static str,
        parameters: &'static str,
        help: &'static str,
        run: impl Fn(&mut World, Args) -> Result<R, String> + Send + Sync + 'static,
    ) -> &mut Self {
        self.add(
            (name, Kind::Function),
            parameters,
            help,
            move |world, values| run(world, Args(values)).map(Into::into),
        );
        self
    }

    pub fn method<R: Into<Data>>(
        &mut self,
        name: &'static str,
        parameters: &'static str,
        help: &'static str,
        run: impl Fn(&mut World, Entity, Args) -> Result<R, String> + Send + Sync + 'static,
    ) -> &mut Self {
        self.add(
            (name, Kind::Method),
            parameters,
            help,
            move |world, values| {
                on_object(world, values, |world, entity, args| {
                    run(world, entity, args).map(Into::into)
                })
            },
        );
        self
    }

    /// A property that can be read.
    pub fn get<R: Into<Data>>(
        &mut self,
        name: &'static str,
        help: &'static str,
        run: impl Fn(&mut World, Entity) -> Result<R, String> + Send + Sync + 'static,
    ) -> &mut Self {
        self.add((name, Kind::Get), "", help, move |world, values| {
            on_object(world, values, |world, entity, _| {
                run(world, entity).map(Into::into)
            })
        });
        self
    }

    /// Makes a property writable. The new value is the first argument.
    pub fn set(
        &mut self,
        name: &'static str,
        run: impl Fn(&mut World, Entity, Args) -> Result<(), String> + Send + Sync + 'static,
    ) -> &mut Self {
        self.add((name, Kind::Set), "", "", move |world, values| {
            on_object(world, values, |world, entity, args| {
                run(world, entity, args).map(Into::into)
            })
        });
        self
    }

    /// A list of everything, as Markdown.
    pub fn document(&self) -> String {
        let mut text = String::new();
        let mut section = |title: &str, kind: Kind, line: &dyn Fn(&Item) -> String| {
            let mut items: Vec<&Item> = self.items.iter().filter(|i| i.kind == kind).collect();
            items.sort_by_key(|item| (item.name.contains('.'), item.name));
            write!(text, "## {title}\n\n").expect("writing to text never fails");
            for item in items {
                writeln!(text, "- `{}`: {}", line(item), item.help).expect("same here");
            }
            text.push('\n');
        };
        section("Functions", Kind::Function, &|item| {
            format!("{}({})", item.name, item.parameters)
        });
        section("Properties of objects", Kind::Get, &|item| {
            let writable = |other: &Item| other.kind == Kind::Set && other.name == item.name;
            let note = if self.items.iter().any(writable) {
                ""
            } else {
                " (read only)"
            };
            format!("object.{}{note}", item.name)
        });
        section("Functions of objects", Kind::Method, &|item| {
            format!("object:{}({})", item.name, item.parameters)
        });
        text.truncate(text.trim_end().len());
        text.push('\n');
        text
    }
}
