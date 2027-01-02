//! Makes the file of a library: `cargo run --example pack -- plugins/gray gray.cglib`.
//! Plugins whose source lies there are built first. The folder may be in any repository.
use compguru_plugins::pack;
use std::{
    env,
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Command,
};

/// Builds every plugin of the library in `folder` and gives the bytes of its file.
/// The target folder is one of its own, so that a running `cargo` is not waited
/// for.
pub fn build(folder: &Path) -> Vec<u8> {
    plugins(folder);
    pack(folder).unwrap_or_else(|e| panic!("{e}"))
}

/// Those of the libraries inside as well.
fn plugins(folder: &Path) {
    let inside = |name: &str| {
        let all = folder.join(name).read_dir().into_iter().flatten();
        all.map(|entry| entry.expect("a folder").path())
    };
    inside("libraries").for_each(|library| plugins(&library));
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = plain(&root).expect("the repository");
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let target = target.join("plugins");
    let home = env::home_dir().expect("a home");
    let registry = env::var_os("CARGO_HOME").map_or_else(|| home.join(".cargo"), PathBuf::from);
    for plugin in inside("plugins") {
        let manifest = plugin.join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        let own = workspace(&cargo, &manifest);
        // The texts of faults name the files of the source. Not with the folders of
        // this computer.
        let away = [(&registry, "cargo"), (&root, "compguru"), (&own, "plugins")];
        let flags = away.map(|(from, to)| format!("--remap-path-prefix={}={to}", from.display()));
        let done = Command::new(&cargo)
            .args(["build", "--release", "--locked", "--quiet"])
            .args(["--target", "wasm32-unknown-unknown"])
            .arg("--manifest-path")
            .arg(&manifest)
            .arg("--target-dir")
            .arg(&target)
            .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
            .status()
            .expect("cargo");
        assert!(done.success(), "{} is not built", plugin.display());
        // The package is called like its folder.
        let name = plugin.file_name().expect("a name").to_string_lossy();
        let made = target
            .join("wasm32-unknown-unknown/release")
            .join(format!("{}.wasm", name.replace('-', "_")));
        let code = std::fs::read(made).unwrap_or_else(|_| {
            panic!("the package in {} must be called {name}", plugin.display())
        });
        for path in [&home, &root, &registry, &own] {
            let path = path.to_string_lossy();
            let found = code.windows(path.len()).any(|w| w == path.as_bytes());
            assert!(!found, "{name} holds the path {path}");
        }
        std::fs::write(plugin.join("tool.wasm"), code).expect("a place for the plugin");
    }
}

/// The whole path as the compiler writes it: Windows puts `\\?\` before the one it gives.
fn plain(path: &Path) -> Option<PathBuf> {
    let whole = path.canonicalize().ok()?;
    let text = whole.to_str().and_then(|text| text.strip_prefix(r"\\?\"));
    Some(text.map_or_else(|| whole.clone(), PathBuf::from))
}

/// The repository of a plugin, which may be another one than this.
fn workspace(cargo: &OsStr, manifest: &Path) -> PathBuf {
    let told = Command::new(cargo)
        .args(["locate-project", "--workspace", "--message-format", "plain"])
        .arg("--manifest-path")
        .arg(manifest)
        .output()
        .expect("cargo");
    let text = String::from_utf8(told.stdout).expect("a path");
    let whole = plain(Path::new(text.trim()));
    let whole = whole.unwrap_or_else(|| panic!("{} belongs to no project", manifest.display()));
    whole.parent().expect("its folder").into()
}

#[allow(dead_code)]
fn main() {
    let mut args = env::args_os().skip(1).map(PathBuf::from);
    let (Some(folder), Some(to)) = (args.next(), args.next()) else {
        panic!("pack FOLDER FILE.cglib");
    };
    let bytes = build(&folder);
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).expect("a folder");
    }
    std::fs::write(&to, &bytes).expect("a place for the file");
    println!("{}: {} bytes", to.display(), bytes.len());
}
