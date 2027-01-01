//! The file of a library.
use crate::fields::{self, Field};
use crate::page::Page;
use crate::sandbox;
use compguru_net::{Diagnostic, Result, fail};
use compguru_project::{Refused, Version, identifier, read_within, unpack};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Write},
    path::Path,
};
use zip::{CompressionMethod, DateTime, ZipWriter, write::SimpleFileOptions};

pub const EXTENSION: &str = "cglib";
const MANIFEST: &str = "library.json";
/// The number of the format. A newer one is refused with a message.
const FORMAT: u32 = 1;

/// Packed, and all that is in it unpacked, projects and libraries included.
const MOST_PACKED: usize = 32 << 20;
const MOST_IN_ALL: u64 = 64 << 20;
const MOST_TEXT: usize = 1 << 20;
/// `page.js` of a plugin with a page of its own.
const MOST_SCRIPT: usize = 8 << 20;
/// Libraries inside of libraries.
const DEEP: usize = 8;
/// Blocks, plugins or libraries that one library has.
const MOST: usize = 64;

/// The same in the languages of the program.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub en: String,
    pub uk: String,
}

impl Words {
    /// It is there, and one line can hold it.
    pub(crate) fn short(&self) -> bool {
        let well = |text: &String| {
            !text.trim().is_empty()
                && text.chars().nth(300).is_none()
                && !text.contains(char::is_control)
        };
        well(&self.en) && well(&self.uk)
    }
}

/// `library.json`
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    id: String,
    version: String,
    name: Words,
    author: String,
    licence: String,
}

#[derive(Deserialize)]
struct Number {
    format: u32,
}

/// `plugin.json`
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Told {
    name: Words,
    /// What it does, in a sentence.
    about: Words,
    /// Without fields and without a page only other plugins ask it.
    #[serde(default)]
    fields: Option<Vec<Field>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    pub id: String,
    pub version: Version,
    pub name: Words,
    pub author: String,
    pub licence: String,
    /// The texts of `README.md` and of `README.uk.md`, which may be missing. They are
    /// shown as text and nothing else.
    pub about: Words,
    pub blocks: Vec<Block>,
    pub plugins: Vec<Plugin>,
    /// They are known only here.
    pub libraries: Vec<Library>,
}

/// A project whose circuits become elements of the one that takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub id: String,
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plugin {
    pub id: String,
    pub name: Words,
    pub about: Words,
    pub fields: Option<Vec<Field>>,
    /// It is shown in place of fields and answers.
    pub(crate) page: Option<Page>,
    pub(crate) code: Vec<u8>,
}

type Files = BTreeMap<String, Vec<u8>>;

pub fn read(bytes: &[u8]) -> Result<Library> {
    let mut left = MOST_IN_ALL;
    let files = unpack(bytes, MOST_PACKED, &mut left).map_err(|refused| match refused {
        Refused::Foreign(why) => Diagnostic::new("library_foreign", why),
        Refused::Damaged(name) => Diagnostic::new("library_damaged", name),
        Refused::Large(name) => Diagnostic::new("library_size", name),
    })?;
    if !files.contains_key(MANIFEST) {
        return fail("library_foreign", MANIFEST);
    }
    let mut above = vec![];
    library(&files, "", &mut above, &mut left)
}

/// The names of the folders or files that lie right in the folder `at`.
fn inside(files: &Files, at: &str) -> BTreeSet<String> {
    let names = files.keys().filter_map(|name| name.strip_prefix(at));
    let first = |name: &str| name.split('/').next().unwrap_or_default().to_owned();
    names.map(first).collect()
}

/// The library whose files lie in the folder `at`. `above` are those that hold
/// it.
fn library(files: &Files, at: &str, above: &mut Vec<String>, left: &mut u64) -> Result<Library> {
    let wrong = |field: &str| Diagnostic::new("library_damaged", format!("{at}{field}"));
    if above.len() > DEEP {
        return fail("library_depth", at);
    }
    let text = |name: &str| -> Result<&str> {
        let bytes = files
            .get(&format!("{at}{name}"))
            .ok_or_else(|| wrong(name))?;
        let text = std::str::from_utf8(bytes).map_err(|_| wrong(name))?;
        if text.len() > MOST_TEXT {
            return fail("library_size", format!("{at}{name}"));
        }
        Ok(text)
    };
    fn json<T: DeserializeOwned>(text: &str, name: String) -> Result<T> {
        // Where, and not what: the words are those of the file, which is not to speak
        // in the name of the program.
        let place = |e: serde_json::Error| format!("{name}:{}:{}", e.line(), e.column());
        serde_json::from_str(text).map_err(|e| Diagnostic::new("library_damaged", place(e)))
    }
    let manifest = text(MANIFEST)?;
    let Number { format } = json(manifest, format!("{at}{MANIFEST}"))?;
    if format == 0 || format > FORMAT {
        return fail("library_newer", format.to_string());
    }
    let m: Manifest = json(manifest, format!("{at}{MANIFEST}"))?;
    let line = |text: &str| text.chars().nth(200).is_none() && !text.contains(char::is_control);
    for (field, well) in [
        ("id", identifier(&m.id) && !device(&m.id)),
        ("name", m.name.short()),
        ("author", line(&m.author)),
        ("licence", line(&m.licence)),
    ] {
        if !well {
            return Err(wrong(field));
        }
    }
    if above.contains(&m.id) {
        return fail("library_inside_itself", &m.id);
    }
    let listed = |folder: &str| -> Result<BTreeSet<String>> {
        let all = inside(files, &format!("{at}{folder}/"));
        match all.len() > MOST {
            true => fail("library_size", format!("{at}{folder}")),
            false => Ok(all),
        }
    };
    let mut blocks = vec![];
    for name in listed("blocks")? {
        let field = format!("blocks/{name}");
        let id = name.strip_suffix(".cg").filter(|id| identifier(id));
        let bytes = files.get(&format!("{at}{field}"));
        let (Some(id), Some(bytes)) = (id, bytes) else {
            return Err(wrong(&field));
        };
        let project = read_within(bytes, left)
            .map_err(|e| Diagnostic::new(e.code, format!("{at}{field} {}", e.field)))?;
        blocks.push(Block {
            id: id.into(),
            name: project.name,
            bytes: bytes.clone(),
        });
    }
    let mut plugins = vec![];
    for id in listed("plugins")? {
        let field = format!("plugins/{id}/plugin.json");
        if !identifier(&id) {
            return Err(wrong(&field));
        }
        let told: Told = json(text(&field)?, format!("{at}{field}"))?;
        for (what, words) in [("name", &told.name), ("about", &told.about)] {
            if !words.short() {
                return Err(wrong(&format!("{field}: {what}")));
            }
        }
        fields::check(told.fields.as_deref().unwrap_or_default())
            .map_err(|what| wrong(&format!("{field}: {what}")))?;
        let field = format!("plugins/{id}/tool.wasm");
        let code = files
            .get(&format!("{at}{field}"))
            .ok_or_else(|| wrong(&field))?;
        sandbox::check(code).map_err(|e| Diagnostic::new(e.code, format!("{at}{field}")))?;
        let page = page(files, &format!("{at}plugins/{id}/"), code)?;
        if page.is_some() && told.fields.is_some() {
            return Err(wrong(&format!("plugins/{id}/plugin.json: fields")));
        }
        plugins.push(Plugin {
            id,
            name: told.name,
            about: told.about,
            fields: told.fields,
            page,
            code: code.clone(),
        });
    }
    let version = m.version.parse().map_err(|_| wrong("version"))?;
    let told = |name: &str| match files.contains_key(&format!("{at}{name}")) {
        true => text(name).map(str::to_owned),
        false => Ok(String::new()),
    };
    let mut about = Words {
        en: told("README.md")?,
        uk: told("README.uk.md")?,
    };
    // One of them is better than nothing.
    if about.en.trim().is_empty() {
        about.en.clone_from(&about.uk);
    } else if about.uk.trim().is_empty() {
        about.uk.clone_from(&about.en);
    }
    above.push(m.id.clone());
    let mut libraries = vec![];
    for id in listed("libraries")? {
        let one = library(files, &format!("{at}libraries/{id}/"), above, left)?;
        if one.id != id {
            return Err(wrong(&format!("libraries/{id}")));
        }
        libraries.push(one);
    }
    above.pop();
    Ok(Library {
        id: m.id,
        version,
        name: m.name,
        author: m.author,
        licence: m.licence,
        about,
        blocks,
        plugins,
        libraries,
    })
}

/// The page of the plugin in the folder `at`, if it has one.
fn page(files: &Files, at: &str, code: &[u8]) -> Result<Option<Page>> {
    let read = |name: &str, most: usize| -> Result<Option<&str>> {
        let Some(bytes) = files.get(&format!("{at}{name}")) else {
            return Ok(None);
        };
        if bytes.len() > most {
            return fail("library_size", format!("{at}{name}"));
        }
        let text = std::str::from_utf8(bytes);
        text.map(Some)
            .map_err(|_| Diagnostic::new("library_damaged", format!("{at}{name}")))
    };
    match (read("page.js", MOST_SCRIPT)?, read("page.css", MOST_TEXT)?) {
        (Some(script), style) => Ok(Some(Page::new(script, style.unwrap_or_default(), code))),
        (None, Some(_)) => fail("library_damaged", format!("{at}page.js")),
        (None, None) => Ok(None),
    }
}

/// The file out of a folder with the same things in it. What belongs to the
/// source of a plugin stays outside. The same folder always gives the same bytes.
pub fn pack(folder: &Path) -> Result<Vec<u8>> {
    let failed = |e: &dyn std::fmt::Display| Diagnostic::new("file_read_failed", e.to_string());
    let mut names = vec![String::new()];
    let mut files = vec![];
    while let Some(at) = names.pop() {
        for entry in std::fs::read_dir(folder.join(&at)).map_err(|e| failed(&e))? {
            let entry = entry.map_err(|e| failed(&e))?;
            let name = format!("{at}{}", entry.file_name().to_string_lossy());
            let kind = entry.file_type().map_err(|e| failed(&e))?;
            let parts: Vec<&str> = name.split('/').collect();
            // `libraries/ID/libraries/ID/…`, and below it what every library has.
            let nested = parts.chunks(2).take_while(|c| c[0] == "libraries").count();
            let own = &parts[(2 * nested).min(parts.len())..];
            if kind.is_dir() {
                if matches!(
                    own,
                    [] | ["blocks" | "plugins" | "libraries"] | ["plugins", _]
                ) {
                    names.push(format!("{name}/"));
                }
            } else if own.first() == Some(&"blocks") && !name.ends_with(".cg") {
                // The system puts files of its own there.
            } else if matches!(
                own,
                [MANIFEST | "README.md" | "README.uk.md" | "LICENCES.txt"]
                    | ["blocks", _]
                    | [
                        "plugins",
                        _,
                        "plugin.json" | "tool.wasm" | "page.js" | "page.css"
                    ]
            ) {
                files.push(name);
            }
        }
    }
    // The manifest first: whoever looks into the file sees what it is.
    files.sort_by_key(|name| (name != MANIFEST, name.clone()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644);
    let mut zip = ZipWriter::new(Cursor::new(vec![]));
    for name in files {
        let bytes = std::fs::read(folder.join(&name)).map_err(|e| failed(&e))?;
        zip.start_file(name, options).map_err(|e| failed(&e))?;
        zip.write_all(&bytes).map_err(|e| failed(&e))?;
    }
    let bytes = zip.finish().map_err(|e| failed(&e))?.into_inner();
    useful(&read(&bytes)?)?;
    Ok(bytes)
}

/// Whether each block has a circuit that can be an element. The author hears it
/// here, before a person tries to add it.
fn useful(library: &Library) -> Result<()> {
    for block in &library.blocks {
        let mut project = compguru_project::read(&block.bytes)?;
        project.give_all_legs()?;
        if project.elements().next().is_none() {
            return fail("library_empty", format!("blocks/{}.cg", block.id));
        }
    }
    library.libraries.iter().try_for_each(useful)
}

/// Names that Windows keeps for itself, with any ending. The file of the library is
/// called by its ID.
fn device(id: &str) -> bool {
    let port = id.strip_prefix("com").or_else(|| id.strip_prefix("lpt"));
    matches!(id, "con" | "prn" | "aux" | "nul") || port.is_some_and(|n| n.len() == 1)
}
