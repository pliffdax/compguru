//! A project as one file, and as a folder with the same files in it.
use crate::{
    Circuit, FORMAT, Project,
    circuit::{identifier, json},
};
use compguru_net::{Diagnostic, Result, fail};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    io::{Cursor, Read, Write},
    path::Path,
};
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

pub const EXTENSION: &str = "cg";
const MANIFEST: &str = "compguru.json";
/// Another program has files that end in `.cg`, and this is inside of them.
const WORK: &str = "manifest.json";

/// Far more than anybody draws.
const MOST_FILES: usize = 1000;
const MOST_PACKED: usize = 64 << 20;
const MOST_IN_ONE: u64 = 16 << 20;
const MOST_IN_ALL: u64 = 128 << 20;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    kind: String,
    name: String,
    main: String,
    circuits: Vec<Entry>,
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
    let mut files = Files::new();
    let mut circuits = vec![];
    for (id, circuit) in &project.circuits {
        let name = match plain(&circuit.name) {
            name if name.is_empty() => id.clone(),
            name => name,
        };
        let path = format!("circuits/{name}.json");
        // Two circuits may have one name.
        let path = match files.contains_key(&path) {
            true => format!("circuits/{name}-{id}.json"),
            false => path,
        };
        files.insert(path.clone(), circuit.write());
        circuits.push(Entry {
            id: id.clone(),
            file: path,
        });
    }
    let lines: Vec<String> = circuits.iter().map(json).collect();
    let manifest = format!(
        "{{\n  \"format\": {FORMAT},\n  \"kind\": \"project\",\n  \"name\": {},\n  \"main\": {},\n  \"circuits\": [\n    {}\n  ]\n}}\n",
        json(&project.name),
        json(&project.main),
        lines.join(",\n    ")
    );
    files.insert(MANIFEST.into(), manifest);
    Ok(files)
}

fn project(files: &Files) -> Result<Project> {
    let damaged = |e: serde_json::Error| Diagnostic::new("project_damaged", e.to_string());
    let Some(text) = files.get(MANIFEST) else {
        return fail(
            match files.contains_key(WORK) {
                true => "project_other",
                false => "project_foreign",
            },
            "",
        );
    };
    let Number { format } = serde_json::from_str(text).map_err(damaged)?;
    if format > FORMAT {
        return fail("project_newer", format.to_string());
    }
    let manifest: Manifest = serde_json::from_str(text).map_err(damaged)?;
    if manifest.kind != "project" || format == 0 {
        return fail("project_newer", manifest.kind);
    }
    let mut ids = HashSet::new();
    let mut circuits = vec![];
    for Entry { id, file } in manifest.circuits {
        if !identifier(&id) || !ids.insert(id.clone()) {
            return fail("project_damaged", id);
        }
        let Some(text) = files.get(&file) else {
            return fail("project_damaged", file);
        };
        let circuit = Circuit::read(text)
            .map_err(|e| Diagnostic::new(e.code, format!("{file}: {}", e.field)))?;
        circuits.push((id, circuit));
    }
    let project = Project {
        name: manifest.name,
        main: manifest.main,
        circuits,
    };
    project.check()?;
    Ok(project)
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

pub fn read(bytes: &[u8]) -> Result<Project> {
    if bytes.len() > MOST_PACKED {
        return fail("project_size", "");
    }
    let damaged = |e: zip::result::ZipError| Diagnostic::new("project_foreign", e.to_string());
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(damaged)?;
    if zip.len() > MOST_FILES {
        return fail("project_size", "");
    }
    let mut files = Files::new();
    let mut left = MOST_IN_ALL;
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(damaged)?;
        if file.is_dir() {
            continue;
        }
        let name = file.name().map_err(damaged)?.into_owned();
        let strange = file.is_symlink()
            || name.contains(['\\', ':', '\0'])
            || name.split('/').any(|part| matches!(part, "" | "." | ".."));
        if strange || files.contains_key(&name) {
            return fail("project_damaged", name);
        }
        // What is there counts, not what the file says of itself.
        let most = left.min(MOST_IN_ONE);
        let mut bytes = vec![];
        file.take(most + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Diagnostic::new("project_damaged", &name))?;
        if bytes.len() as u64 > most {
            return fail("project_size", name);
        }
        left -= bytes.len() as u64;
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
    let failed = |e: std::io::Error| Diagnostic::new("file_read_failed", e.to_string());
    let mut files = Files::new();
    let mut add = |name: String| -> Result<()> {
        let text = std::fs::read_to_string(folder.join(&name)).map_err(failed)?;
        files.insert(name, text);
        Ok(())
    };
    add(MANIFEST.into())?;
    for entry in std::fs::read_dir(folder.join("circuits")).map_err(failed)? {
        let name = entry.map_err(failed)?.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".json") {
            add(format!("circuits/{name}"))?;
        }
    }
    project(&files)
}
