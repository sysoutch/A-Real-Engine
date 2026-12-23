fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    real_editor::run(lighthouse::game);
}
