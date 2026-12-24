//! Writes `docs/script-api.md`, the list of everything scripts can call:
//! `cargo run -p real_runtime --example script_api`.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::io::Result<()> {
    let mut app = real_engine::app::App::new();
    app.insert_resource(real_audio::Audio::silent());
    app.add_plugin(real_runtime::plugin);
    let api = app.world.resource::<real_script::ScriptApi>();
    let text = format!(
        "# Script functions\n\nMade by `cargo run -p real_runtime --example script_api`. \
         See [scripting](scripting.md)\nfor how to write scripts. Arguments in brackets can be \
         left out.\n\n{}\n## In JavaScript and TypeScript\n\nThe same functions with their types. \
         See [JavaScript](javascript.md). `Key` and the other \
         short names stand for\nnames such as `\"space\"`, which code editors suggest.\n\n```ts\n{}```\n",
        api.document(),
        real_script::signatures(api)
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/script-api.md");
    std::fs::write(path, text)
}
