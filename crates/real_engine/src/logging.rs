/// Shows log messages in the terminal, or in a browser's console. Does nothing
/// if the program already set up its own log.
pub fn show_log() {
    #[cfg(target_arch = "wasm32")]
    console_log::init_with_level(log::Level::Info).ok();
    #[cfg(not(target_arch = "wasm32"))]
    if log::set_logger(&Terminal).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct Terminal;

#[cfg(not(target_arch = "wasm32"))]
impl log::Log for Terminal {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        // These report every detail of their work.
        let chatty = ["wgpu", "naga", "winit", "gilrs", "symphonia"];
        let target = metadata.target();
        let is_chatty = chatty.iter().any(|name| target.starts_with(name));
        metadata.level()
            <= if is_chatty {
                log::Level::Warn
            } else {
                log::Level::Info
            }
    }

    fn log(&self, record: &log::Record) {
        use std::io::Write;
        if self.enabled(record.metadata()) {
            // Whoever started this may not listen any more, which `eprintln` takes badly.
            writeln!(std::io::stderr(), "{}: {}", record.level(), record.args()).ok();
        }
    }

    fn flush(&self) {}
}
