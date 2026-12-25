//! Scripts made by connecting nodes instead of writing text.
//!
//! A [`Graph`] is what the file holds. [`Catalogue`] knows every node there is;
//! most of them come from [`crate::ScriptApi`], so a new function of the engine
//! is a new node as well. `compile` turns a graph into steps, and `run` runs
//! them.

mod builtin;
mod catalogue;
mod compile;
mod engine;
mod graph;
mod kind;
mod markdown;
mod math;
mod run;
#[cfg(test)]
mod tests;
mod text;

pub use self::builtin::usual_place;
pub use self::catalogue::{
    is_about_function, is_about_variable, readable, Catalogue, Definition, Socket, Usual, CALL,
    CHANGE, FUNCTION, GET, GIVE_BACK, SET,
};
pub use self::compile::{definitions, message_name, mistakes, Mistake};
pub use self::engine::write as write_value;
pub use self::graph::{
    usual_of, Frame, Function, Graph, Input, Node, NodeId, Variable, Wire, NODES_END, THEN,
};
pub use self::kind::{Kind, Names};
pub use self::markdown::{
    from_markdown, instructions, to_markdown, FromMarkdown, Problem, Section, EXAMPLE, HOW_TO,
};
pub use self::run::{failure_of, variables_of, Failure, NodeWatch};
pub(crate) use self::run::{properties, register, run};
pub use self::text::{to_text, TextLanguage};
