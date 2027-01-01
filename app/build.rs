/// Every question that a window may ask. Which window may ask which one, the files in
/// `capabilities` say.
const COMMANDS: &[&str] = &[
    "ask",
    "forget",
    "save",
    "downloads",
    "open_project",
    "save_project",
    "recent",
    "open_window",
    "open_plugin",
    "give",
    "taken",
    "look",
    "showing",
    "leave",
    "question",
];

fn main() {
    let own = tauri_build::AppManifest::new().commands(COMMANDS);
    let all = tauri_build::Attributes::new().app_manifest(own);
    tauri_build::try_build(all).expect("the program can be built");
}
