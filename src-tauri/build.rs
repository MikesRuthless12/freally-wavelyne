//! Tauri's build script. It generates the context the runtime reads from
//! `tauri.conf.json`, so a malformed config fails at compile time rather than
//! at launch.

fn main() {
    tauri_build::build();
}
