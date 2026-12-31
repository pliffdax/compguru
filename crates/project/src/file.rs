//! A project as one file, and as a folder with the same files in it.
use crate::{
    Circuit, FORMAT, Given, Project,
    circuit::{identifier, json},
    library::DEEP,
    standard::recent,
};
use compguru_net::{Diagnostic, Result, fail};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    io::{Cursor, Read, Write},
    path::Path,
    sync::Arc,
};
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

pub const EXTENSION: &str = "cg";
const MANIFEST: &str = "compguru.json";
/// Another program has files that end in `.cg`, and this is inside of them.
const WORK: &str = "manifest.json";

/// What a project without libraries and recent elements needs, so that an older
/// program reads it.
const PLAIN: u32 = 2;
/// The same without looks of one's own.
const USUAL: u32 = 3;
/// The same without conditions whose lines begin at other corners, and without
/// RS flip-flops.
const DRESSED: u32 = 4;
/// The folder of the libraries, each in one that is called by its ID.
const LIBRARIES: &str = "libraries";

/// Far more than anybody draws.
const MOST_FILES: usize = 1000;
const MOST_PACKED: usize = 64 << 20;
const MOST_IN_ONE: u64 = 16 << 20;
const MOST_IN_ALL: u64 = 128 << 20;
/// Letters in the name of a project or a circuit, and in the name of an author.
const LONG: usize = 1000;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    kind: String,
    /// Without it the ID of the first circuit is that of the project.
    #[serde(default)]
    id: Option<String>,
    name: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    author: String,
    #[serde(default)]
    licence: String,
    #[serde(default)]
    draft: bool,
    main: String,
    circuits: Vec<Entry>,
    /// The IDs of the libraries that lie in `libraries/`.
    #[serde(default)]
    libraries: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    file: String,
}

/// Read before all the rest: a newer format may have anything else in it.
#[derive(Deserialize)]
struct Number {
    format: u32,
}

/// The names of the files and what is in them.
type Files = BTreeMap<String, String>;

/// Letters and digits of the name, so that the files can be told apart.
fn plain(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars().take(40) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').into()
}

fn files(project: &Project) -> Result<Files> {
    project.check()?;
    project.check_libraries(&mut vec![])?;
    let mut files = Files::new();
    collect(project, "", &mut files);
    let most = files.values().map(String::len).max().unwrap_or(0) as u64;
    let all: u64 = files.values().map(|f| f.len() as u64).sum();
    if files.len() > MOST_FILES || most > MOST_IN_ONE || all > MOST_IN_ALL {
        return fail("project_size", "");
    }
    Ok(files)
}

/// Whether the project can be written to a file and read from it again.
pub(crate) fn fits(project: &Project) -> Result<()> {
    files(project).map(|_| ())
}

/// The files of a project, and of the libraries in it, under the folder `at`.
fn collect(project: &Project, at: &str, files: &mut Files) {
    let mut circuits = vec![];
    for (id, circuit) in &project.circuits {
        let name = match plain(&circuit.name) {
            name if name.is_empty() => id.clone(),
            name => name,
        };
        let path = format!("circuits/{name}.json");
        // Two circuits may have one name.
        let path = match files.contains_key(&format!("{at}{path}")) {
            true => format!("circuits/{name}-{id}.json"),
            false => path,
        };
        files.insert(format!("{at}{path}"), circuit.write());
        circuits.push(Entry {
            id: id.clone(),
            file: path,
        });
    }
    let list = |name: &str, lines: Vec<String>| {
        let lines = lines.join(",\n    ");
        (json(&name), format!("[\n    {lines}\n  ]"))
    };
    let mut fields = vec![];
    let mut add = |name: &str, value: String| fields.push((json(&name), value));
    let known = project.circuits.first().is_some_and(|c| c.0 == project.id);
    let mut elements = project.circuits.iter().flat_map(|(_, c)| &c.board.elements);
    let plain = known
        && project.given.is_none()
        && project.libraries.is_empty()
        && !elements.any(|e| recent(&e.part));
    let any = |of: fn(&Circuit) -> bool| project.circuits.iter().any(|(_, c)| of(c));
    let format = if any(Circuit::cornered) {
        FORMAT
    } else if any(Circuit::dressed) {
        DRESSED
    } else if plain {
        PLAIN
    } else {
        USUAL
    };
    add("format", format.to_string());
    add("kind", json(&"project"));
    if !known {
        add("id", json(&project.id));
    }
    add("name", json(&project.name));
    if let Some(g) = &project.given {
        add("version", json(&g.version.to_string()));
        add("author", json(&g.author));
        add("licence", json(&g.licence));
        if g.draft {
            add("draft", json(&true));
        }
    }
    add("main", json(&project.main));
    fields.push(list("circuits", circuits.iter().map(json).collect()));
    if !project.libraries.is_empty() {
        let ids = project.libraries.iter().map(|l| json(&l.id));
        fields.push(list("libraries", ids.collect()));
    }
    let fields = fields
        .iter()
        .map(|(name, value)| format!("  {name}: {value}"));
    let fields: Vec<String> = fields.collect();
    files.insert(
        format!("{at}{MANIFEST}"),
        format!("{{\n{}\n}}\n", fields.join(",\n")),
    );
    for library in &project.libraries {
        collect(library, &format!("{at}{LIBRARIES}/{}/", library.id), files);
    }
}

fn project(files: &Files) -> Result<Project> {
    if !files.contains_key(MANIFEST) {
        return fail(
            match files.contains_key(WORK) {
                true => "project_other",
                false => "project_foreign",
            },
            "",
        );
    }
    let project = tree(files, "", 0)?;
    project.check()?;
    project.check_libraries(&mut vec![])?;
    Ok(project)
}

/// The project whose files lie in the folder `at`, `deep` libraries inside.
fn tree(files: &Files, at: &str, deep: usize) -> Result<Project> {
    let wrong = |field: &str| Diagnostic::new("project_damaged", format!("{at}{field}"));
    let damaged = |e: serde_json::Error| wrong(&e.to_string());
    if deep > DEEP {
        return fail("library_depth", "");
    }
    let text = files.get(&format!("{at}{MANIFEST}"));
    let text = text.ok_or_else(|| wrong(MANIFEST))?;
    let Number { format } = serde_json::from_str(text).map_err(damaged)?;
    if format > FORMAT {
        return fail("project_newer", format.to_string());
    }
    let manifest: Manifest = serde_json::from_str(text).map_err(damaged)?;
    if manifest.kind != "project" || format == 0 {
        return fail("project_newer", manifest.kind);
    }
    let short = |text: &str| text.chars().nth(LONG).is_none();
    for (field, text) in [
        ("name", &manifest.name),
        ("author", &manifest.author),
        ("licence", &manifest.licence),
    ] {
        if !short(text) {
            return Err(wrong(field));
        }
    }
    let mut ids = HashSet::new();
    let mut circuits = vec![];
    for Entry { id, file } in manifest.circuits {
        if !identifier(&id) || !ids.insert(id.clone()) {
            return Err(wrong(&id));
        }
        let Some(text) = files.get(&format!("{at}{file}")) else {
            return Err(wrong(&file));
        };
        let circuit = Circuit::read(text)
            .map_err(|e| Diagnostic::new(e.code, format!("{at}{file}: {}", e.field)))?;
        if !short(&circuit.name) {
            return Err(wrong(&file));
        }
        circuits.push((id, circuit));
    }
    let id = match (manifest.id, circuits.first()) {
        (Some(id), _) if identifier(&id) => id,
        (None, Some(first)) => first.0.clone(),
        _ => return Err(wrong("id")),
    };
    let given = match manifest.version {
        Some(version) => Some(Given {
            version: version.parse().map_err(|_| wrong("version"))?,
            author: manifest.author,
            licence: manifest.licence,
            draft: manifest.draft,
        }),
        None => None,
    };
    let mut libraries = vec![];
    let mut ids = HashSet::new();
    for id in manifest.libraries {
        // Each mention is read with all that lies in it, so twice would be 2 to the
        // power of the depth.
        if !identifier(&id) || !ids.insert(id.clone()) {
            return Err(wrong(&id));
        }
        let library = tree(files, &format!("{at}{LIBRARIES}/{id}/"), deep + 1)?;
        if library.id != id {
            return Err(wrong(&id));
        }
        libraries.push(Arc::new(library));
    }
    Ok(Project {
        id,
        name: manifest.name,
        main: manifest.main,
        circuits,
        libraries,
        given,
    })
}

/// The same project always gives the same bytes.
pub fn write(project: &Project) -> Result<Vec<u8>> {
    let failed = |e: zip::result::ZipError| Diagnostic::new("file_write_failed", e.to_string());
    let mut zip = ZipWriter::new(Cursor::new(vec![]));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644);
    let mut files = files(project)?;
    let manifest = files.remove_entry(MANIFEST);
    for (name, text) in manifest.into_iter().chain(files) {
        zip.start_file(name, options).map_err(failed)?;
        zip.write_all(text.as_bytes())
            .map_err(|e| Diagnostic::new("file_write_failed", e.to_string()))?;
    }
    Ok(zip.finish().map_err(failed)?.into_inner())
}

/// Why a ZIP is not opened, and the file in it that this is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It is no ZIP at all.
    Foreign(String),
    Damaged(String),
    Large(String),
}

/// The files of a ZIP from anybody by their names. No folder above it, no links,
/// no name twice. `left` is what may still come out of it, and out of those that
/// lie in it.
pub fn unpack(
    bytes: &[u8],
    packed: usize,
    left: &mut u64,
) -> std::result::Result<BTreeMap<String, Vec<u8>>, Refused> {
    if bytes.len() > packed {
        return Err(Refused::Large(String::new()));
    }
    let foreign = |e: zip::result::ZipError| Refused::Foreign(e.to_string());
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(foreign)?;
    if zip.len() > MOST_FILES {
        return Err(Refused::Large(String::new()));
    }
    let mut files = BTreeMap::new();
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(foreign)?;
        if file.is_dir() {
            continue;
        }
        let name = file.name().map_err(foreign)?.into_owned();
        let strange = file.is_symlink()
            || name.contains(['\\', ':', '\0'])
            || name.split('/').any(|part| matches!(part, "" | "." | ".."));
        if strange || files.contains_key(&name) {
            return Err(Refused::Damaged(name));
        }
        // What is there counts, not what the file says of itself.
        let most = (*left).min(MOST_IN_ONE);
        let mut bytes = vec![];
        file.take(most + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Refused::Damaged(name.clone()))?;
        if bytes.len() as u64 > most {
            return Err(Refused::Large(name));
        }
        *left -= bytes.len() as u64;
        files.insert(name, bytes);
    }
    Ok(files)
}

pub fn read(bytes: &[u8]) -> Result<Project> {
    read_within(bytes, &mut MOST_IN_ALL.clone())
}

/// The same for a project that lies in another file. `left` is as in `unpack`.
pub fn read_within(bytes: &[u8], left: &mut u64) -> Result<Project> {
    let all = unpack(bytes, MOST_PACKED, left).map_err(|refused| match refused {
        Refused::Foreign(why) => Diagnostic::new("project_foreign", why),
        Refused::Damaged(name) => Diagnostic::new("project_damaged", name),
        Refused::Large(name) => Diagnostic::new("project_size", name),
    })?;
    let mut files = Files::new();
    for (name, bytes) in all {
        // A work of another program may have pictures inside.
        if let Ok(text) = String::from_utf8(bytes) {
            files.insert(name, text);
        } else if name.ends_with(".json") {
            return fail("project_damaged", name);
        }
    }
    project(&files)
}

/// A project out of the names of its files and what is in them.
pub fn read_files(files: impl IntoIterator<Item = (String, String)>) -> Result<Project> {
    project(&files.into_iter().collect())
}

/// The same files side by side, which is how examples are kept.
pub fn write_folder(project: &Project, folder: &Path) -> Result<()> {
    let failed = |e: std::io::Error| Diagnostic::new("file_write_failed", e.to_string());
    for (name, text) in files(project)? {
        let path = folder.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(failed)?;
        }
        std::fs::write(path, text).map_err(failed)?;
    }
    Ok(())
}

pub fn read_folder(folder: &Path) -> Result<Project> {
    fn add(folder: &Path, at: &str, deep: usize, files: &mut Files) -> std::io::Result<()> {
        let name = format!("{at}{MANIFEST}");
        files.insert(name.clone(), std::fs::read_to_string(folder.join(name))?);
        for entry in std::fs::read_dir(folder.join(format!("{at}circuits")))? {
            let name = entry?.file_name();
            let name = format!("{at}circuits/{}", name.to_string_lossy());
            if name.ends_with(".json") {
                let text = std::fs::read_to_string(folder.join(&name))?;
                files.insert(name, text);
            }
        }
        let libraries = format!("{at}{LIBRARIES}");
        if deep > DEEP || !folder.join(&libraries).is_dir() {
            return Ok(());
        }
        for entry in std::fs::read_dir(folder.join(&libraries))? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                let name = entry.file_name();
                let at = format!("{libraries}/{}/", name.to_string_lossy());
                add(folder, &at, deep + 1, files)?;
            }
        }
        Ok(())
    }
    let mut files = Files::new();
    add(folder, "", 0, &mut files)
        .map_err(|e| Diagnostic::new("file_read_failed", e.to_string()))?;
    project(&files)
}
