// SPDX-License-Identifier: Apache-2.0
//! The map: `crates/map.toml` says the rows, the contexts and the layers, and what may import what. This holds to it the crates of the workspace, the order of the Python package's modules, and the folders and imports of the TypeScript packages. A fault is a line `[ERROR] <path>: <what>`, the form that `members.toml` calls `cases`.
//!
//! What it does not see: a TypeScript import by a package's name, which the package's `exports` map holds, and an import that no `from "…"` or `import "…"` line spells.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::process::{Command, Stdio};

use serde::Deserialize;
use serde_json::Value;

use crate::UNJUDGED;

/// The contexts' page, whose map block this holds to the map.
pub(crate) const PAGE: &str = "docs/spec/contexts.md";

/// The heading above the contexts' page's map block.
const MAP_HEADING: &str = "## 2. The map";

/// The map's file, from the repository's root.
const FILE: &str = "crates/map.toml";

/// The TypeScript packages, each by its folder, whose folder `src` holds a folder for each context.
const PACKAGES: [&str; 2] = ["typescript/kinegraph", "ui/app"];

/// The Python package's folder, which holds a module for each context.
const PYTHON: &str = "python/kinegraph/src/kinegraph";

/// What the map says.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Map {
    /// The rows, from the top.
    rows: Vec<String>,
    /// The contexts, from the top.
    contexts: Vec<String>,
    /// The layers of a context, from the top.
    layers: Vec<String>,
    /// The UI's folders that name no context.
    ui: Vec<String>,
    /// The pairs of contexts of which neither imports the other.
    strangers: Vec<[String; 2]>,
    /// Each row that imports the rows listed alone.
    imports_alone: BTreeMap<String, Vec<String>>,
    /// Each crate, by its folder under `crates/`, that also imports the contexts listed, beside what its row's line allows.
    #[serde(default)]
    imports_also: BTreeMap<String, Vec<String>>,
    /// Each layer that only the rows listed import.
    imported_only_by: BTreeMap<String, Vec<String>>,
}

/// What keeps the map's check from judging: what is wrong, and what to do.
pub(crate) struct Unjudged {
    /// What is wrong.
    pub(crate) what: String,
    /// What to do.
    pub(crate) fix: String,
}

/// Where a crate stands: its row, and its context and layer in the row `contexts`.
struct Place<'a> {
    /// The row.
    row: &'a str,
    /// The context and the layer, in the row `contexts` alone.
    part: Option<(&'a str, &'a str)>,
}

/// Prints each fault of the tree against the map, with `pathspecs` of git's that leave out files of the TypeScript and Python folders, and returns the exit: 1 for any, and 2 where the map, cargo, git or the Python project cannot be read, which `err` says.
pub(crate) fn check(
    pathspecs: &[String],
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<u8> {
    match faults(pathspecs) {
        Ok(faults) => {
            for fault in &faults {
                writeln!(out, "[ERROR] {fault}")?;
            }
            Ok(u8::from(!faults.is_empty()))
        }
        Err(Unjudged { what, fix }) => {
            writeln!(err, "xtask map: {what} — fix: {fix}").map(|()| UNJUDGED)
        }
    }
}

/// Returns the contexts that the map lists, from the top, or what is wrong with the map and what to do: that it cannot be read, or is not of its form.
pub(crate) fn contexts() -> Result<Vec<String>, Unjudged> {
    read().map(|map| map.contexts)
}

/// Returns the map, or what is wrong with it and what to do: that it cannot be read, or is not of its form.
fn read() -> Result<Map, Unjudged> {
    parsed(&file(FILE)?)
}

/// Returns the map that `text` writes, or that it is not of its form and what to do.
fn parsed(text: &str) -> Result<Map, Unjudged> {
    toml::from_str(text).map_err(|error| Unjudged {
        what: format!("`{FILE}` is not the map's form: {error}"),
        fix: format!("Write `{FILE}` as its header says."),
    })
}

/// Returns what the file `path` holds, or that it cannot be read and what to do.
fn file(path: &str) -> Result<String, Unjudged> {
    std::fs::read_to_string(path).map_err(|error| Unjudged {
        what: format!("`{path}` cannot be read: {error}."),
        fix: "Run it from the repository's root.".to_owned(),
    })
}

/// Returns each fault of the tree against the map, or what cannot be read and what to do.
fn faults(pathspecs: &[String]) -> Result<Vec<String>, Unjudged> {
    let text = file(FILE)?;
    let map = parsed(&text)?;
    let read = |program: &str, words: &[&str]| {
        let ran = Command::new(program)
            .args(words)
            .args(pathspecs.iter().filter(|_| program == "git"))
            .stdin(Stdio::null())
            .output();
        let line = format!("`{program} {}`", words.join(" "));
        let ran = ran.map_err(|error| Unjudged {
            what: format!("{line} did not start: {error}."),
            fix: format!("Install `{program}`, and put it on `PATH`."),
        })?;
        let said = String::from_utf8_lossy(&ran.stderr);
        if !ran.status.success() {
            return Err(Unjudged {
                what: format!("{line} failed: {}.", said.trim()),
                fix: "Correct what it says.".to_owned(),
            });
        }
        Ok(String::from_utf8_lossy(&ran.stdout).into_owned())
    };
    let metadata = read(
        "cargo",
        &["metadata", "--format-version", "1", "--no-deps", "--locked"],
    )?;
    let listed = read(
        "git",
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            PACKAGES[0],
            PACKAGES[1],
            PYTHON,
        ],
    )?;
    let pyproject = file("python/pyproject.toml")?;
    let metadata: Value = serde_json::from_str(&metadata).map_err(|error| Unjudged {
        what: format!("`cargo metadata` said no JSON: {error}."),
        fix: "Correct what cargo says.".to_owned(),
    })?;
    let files: Vec<&str> = listed
        .split('\0')
        .filter(|file| std::path::Path::new(file).exists())
        .collect();
    let mut faults = map.crates(&metadata, &text);
    faults.extend(map.python(&pyproject, &files));
    faults.extend(map.typescript(&files));
    faults.extend(map.page(&std::fs::read_to_string(PAGE).unwrap_or_default()));
    Ok(faults)
}

impl Map {
    /// Returns the faults of the workspace's crates under `crates/`: a crate at no place, an import that the map refuses, and a line of `imports-also` in the map's `text` that allows nothing it names. A dependency of tests alone is not read.
    fn crates(&self, metadata: &Value, text: &str) -> Vec<String> {
        let root = metadata["workspace_root"].as_str().unwrap_or_default();
        let folder = |manifest: &str| {
            let manifest = manifest
                .strip_prefix(root)
                .unwrap_or(manifest)
                .trim_start_matches('/');
            manifest
                .strip_suffix("/Cargo.toml")
                .unwrap_or(manifest)
                .to_owned()
        };
        let mut faults = Vec::new();
        let mut held: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for package in metadata["packages"].as_array().into_iter().flatten() {
            let from = folder(package["manifest_path"].as_str().unwrap_or_default());
            let Some(named) = from.strip_prefix("crates/").map(str::to_owned) else {
                continue;
            };
            let imported = held.entry(named.clone()).or_default();
            let Some(at) = self.place(&from) else {
                faults.push(format!("{from}: the crate stands at no place of the map, which is `crates/<row>/<crate>`, or `crates/contexts/<context>/<layer>/<crate>`"));
                continue;
            };
            for dependency in package["dependencies"].as_array().into_iter().flatten() {
                let to = dependency["path"]
                    .as_str()
                    .map(|path| folder(&format!("{path}/Cargo.toml")));
                let to = to.filter(|_| dependency["kind"].as_str() != Some("dev"));
                let to = to.as_deref().and_then(|to| self.place(to));
                if let Some((context, _)) = to.as_ref().and_then(|to| to.part) {
                    imported.insert(context.to_owned());
                }
                if let Some(why) = to.and_then(|to| self.refused(&named, &at, &to)) {
                    faults.push(format!(
                        "{from}/Cargo.toml: it imports `{}`, and {why}",
                        dependency["name"].as_str().unwrap_or_default()
                    ));
                }
            }
        }
        faults.extend(self.also(&held, text));
        faults
    }

    /// Returns the faults of `imports-also`, each at its line of the map's `text`: a line that names no crate of `held`, each by its folder under `crates/` with the contexts that it imports; one whose crate's row has no line under `imports-alone`, so that it allows nothing; and a name that is no context of the map, or a context of which the crate imports no crate.
    fn also(&self, held: &BTreeMap<String, BTreeSet<String>>, text: &str) -> Vec<String> {
        let mut faults = Vec::new();
        for (named, contexts) in &self.imports_also {
            let at = text
                .lines()
                .position(|line| line.trim_start().starts_with(&format!("\"{named}\"")))
                .map_or_else(
                    || FILE.to_owned(),
                    |number| format!("{FILE}:{}", number + 1),
                );
            let Some(imported) = held.get(named) else {
                faults.push(format!("{at}: `imports-also` names `{named}`, which is the folder of no crate of the workspace; write a crate's folder under `crates/`, or remove the line"));
                continue;
            };
            let row = named.split('/').next().unwrap_or_default();
            if !self.imports_alone.contains_key(row) {
                faults.push(format!("{at}: `imports-also` names `{named}`, whose row `{row}` has no line under `imports-alone`, so the line allows nothing; remove it"));
                continue;
            }
            for context in contexts {
                let mend = if contexts.len() == 1 {
                    "remove the line"
                } else {
                    "remove the name"
                };
                if !self.contexts.contains(context) {
                    faults.push(format!("{at}: `imports-also` names `{context}` for `{named}`, and it is no context of the map; name a context of `contexts`, or {mend}"));
                } else if !imported.contains(context) {
                    faults.push(format!("{at}: `imports-also` names `{context}` for `{named}`, which imports no crate of `{context}`; {mend}"));
                }
            }
        }
        faults
    }

    /// Returns the place of the crate in `folder`, or nothing where it stands at none.
    fn place<'a>(&self, folder: &'a str) -> Option<Place<'a>> {
        let parts: Vec<&str> = folder.split('/').collect();
        match parts[..] {
            ["crates", "contexts", context, layer, _]
                if self.contexts.iter().any(|name| name == context)
                    && self.layers.iter().any(|name| name == layer) =>
            {
                Some(Place {
                    row: "contexts",
                    part: Some((context, layer)),
                })
            }
            ["crates", row, _] if row != "contexts" && self.rows.iter().any(|name| name == row) => {
                Some(Place { row, part: None })
            }
            _ => None,
        }
    }

    /// Returns why the map refuses that the crate `named`, by its folder under `crates/`, at `from`, imports `to`, or nothing where it allows it.
    fn refused(&self, named: &str, from: &Place<'_>, to: &Place<'_>) -> Option<String> {
        let rank = |list: &[String], name: &str| list.iter().position(|listed| listed == name);
        let context = to.part.map(|(context, _)| context);
        let also = context.filter(|context| {
            self.imports_also
                .get(named)
                .is_some_and(|contexts| contexts.iter().any(|listed| listed == context))
        });
        if let Some(alone) = self
            .imports_alone
            .get(from.row)
            .filter(|alone| also.is_none() && !alone.iter().any(|row| row == to.row))
        {
            let unnamed = context.map_or_else(String::new, |context| {
                format!(", and no line of `imports-also` names `{named}` with `{context}`")
            });
            return Some(format!(
                "`{}` imports `{}` alone{unnamed}",
                from.row,
                alone.join("`, `")
            ));
        }
        let layer = to.part.map(|(_, layer)| layer);
        if let Some(by) = layer
            .and_then(|layer| self.imported_only_by.get(layer))
            .filter(|by| !by.iter().any(|row| row == from.row))
        {
            return Some(format!(
                "only `{}` imports `{}`",
                by.join("`, `"),
                layer.unwrap_or_default()
            ));
        }
        match (from.part, to.part) {
            (Some((context, above)), Some((same, below))) if context == same => {
                (rank(&self.layers, below) < rank(&self.layers, above))
                    .then(|| format!("the layer `{below}` is above `{above}`"))
            }
            (Some((above, _)), Some((below, _))) => self.order(above, below),
            _ => (rank(&self.rows, to.row) < rank(&self.rows, from.row))
                .then(|| format!("the row `{}` is above `{}`", to.row, from.row)),
        }
    }

    /// Returns why the context `above` may not import the context `below`, or nothing where it may.
    fn order(&self, above: &str, below: &str) -> Option<String> {
        let rank = |name: &str| self.contexts.iter().position(|listed| listed == name);
        if self
            .strangers
            .iter()
            .any(|pair| pair.contains(&above.to_owned()) && pair.contains(&below.to_owned()))
        {
            return Some(format!("`{above}` and `{below}` are strangers"));
        }
        (rank(below) <= rank(above))
            .then(|| format!("the context `{below}` is not below `{above}`"))
    }

    /// Returns the contexts from the top, a line for each, with strangers on one line.
    fn lines(&self) -> Vec<Vec<String>> {
        let mut lines: Vec<Vec<String>> = Vec::new();
        for context in &self.contexts {
            match lines.last_mut() {
                Some(last)
                    if self.strangers.iter().any(|pair| {
                        pair.contains(context)
                            && last.first().is_some_and(|first| pair.contains(first))
                    }) =>
                {
                    last.push(context.clone());
                }
                _ => lines.push(vec![context.clone()]),
            }
        }
        lines
    }

    /// Returns the fault of the contexts' page, where the block under its heading `## 2. The map` is not the map's lines.
    fn page(&self, text: &str) -> Vec<String> {
        let below = text
            .lines()
            .enumerate()
            .skip_while(|(_, line)| *line != MAP_HEADING);
        let mut block = below
            .skip_while(|(_, line)| !line.starts_with("```"))
            .skip(1);
        let start = block.clone().next().map_or(1, |(number, _)| number + 1);
        let held: Vec<Vec<String>> = block
            .by_ref()
            .take_while(|(_, line)| !line.starts_with("```"))
            .map(|(_, line)| line.split('|').map(|name| name.trim().to_owned()).collect())
            .collect();
        let owed = self.lines();
        if held == owed {
            return Vec::new();
        }
        let said = |lines: &[Vec<String>]| {
            let lines: Vec<String> = lines.iter().map(|names| names.join(" | ")).collect();
            lines.join(", ")
        };
        let stands = if held.is_empty() {
            format!("there is no block under `{MAP_HEADING}`")
        } else {
            format!("the page's map stands as {}", said(&held))
        };
        vec![format!(
            "{PAGE}:{start}: {stands}, and the map's is {}; write the map's lines in a fenced block under `{MAP_HEADING}`, one line from the top for each, strangers on one line split by `|`",
            said(&owed)
        )]
    }

    /// Returns the faults of the Python package: a module's folder that names no context, and an order of import-linter's layers that is not the map's, two strangers on one line.
    fn python(&self, pyproject: &str, files: &[&str]) -> Vec<String> {
        let mut faults = self.unnamed(files, PYTHON, &[]);
        let pyproject: toml::Table = pyproject.parse().unwrap_or_default();
        let contracts = pyproject
            .get("tool")
            .and_then(|tool| tool.get("importlinter"))
            .and_then(|linter| linter.get("contracts"));
        let layers = contracts.and_then(toml::Value::as_array).and_then(|all| {
            all.iter()
                .find(|one| one.get("type").and_then(toml::Value::as_str) == Some("layers"))
        });
        let layers = layers
            .and_then(|layers| layers.get("layers"))
            .and_then(toml::Value::as_array)
            .cloned()
            .unwrap_or_default();
        let held: Vec<Vec<String>> = layers
            .iter()
            .filter_map(toml::Value::as_str)
            .map(|line| {
                let names = line
                    .split('|')
                    .map(|name| name.trim().trim_matches(['(', ')']).to_owned());
                names
                    .filter(|name| self.contexts.contains(name))
                    .collect::<Vec<_>>()
            })
            .filter(|names| !names.is_empty())
            .collect();
        let owed = self.lines();
        if held != owed {
            let line = |layers: &[Vec<String>]| {
                layers
                    .iter()
                    .map(|names| names.join(" | "))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            faults.push(format!(
                "python/pyproject.toml: import-linter's layers stand as {}, and the map's as {}",
                line(&held),
                line(&owed)
            ));
        }
        faults
    }

    /// Returns the faults of the TypeScript packages: a folder that names no context, a relative import that leaves its package, and one that the map's order refuses.
    fn typescript(&self, files: &[&str]) -> Vec<String> {
        let mut faults = Vec::new();
        for package in PACKAGES {
            let beside: &[String] = if package == "ui/app" { &self.ui } else { &[] };
            faults.extend(self.unnamed(files, &format!("{package}/src"), beside));
        }
        for file in files.iter().filter(|file| {
            matches!(
                std::path::Path::new(file)
                    .extension()
                    .and_then(std::ffi::OsStr::to_str),
                Some("ts" | "tsx")
            )
        }) {
            let Some(package) = PACKAGES
                .iter()
                .find(|package| file.starts_with(&format!("{package}/")))
            else {
                continue;
            };
            let text = std::fs::read_to_string(file).unwrap_or_default();
            for (number, line) in text.lines().enumerate() {
                let Some(path) = spoken(line).filter(|path| path.starts_with('.')) else {
                    continue;
                };
                let to = joined(file, path);
                let why = if to.starts_with(&format!("{package}/")) {
                    let context = |path: &str| {
                        path.strip_prefix(&format!("{package}/src/"))?
                            .split_once('/')
                            .map(|(context, _)| context.to_owned())
                    };
                    let both = context(file).zip(context(&to)).filter(|(above, below)| {
                        above != below
                            && self.contexts.contains(above)
                            && self.contexts.contains(below)
                    });
                    let shell = context(file).zip(context(&to)).filter(|(above, below)| {
                        self.contexts.contains(above) && self.ui.contains(below)
                    });
                    let shell =
                        shell.map(|(_, below)| format!("`{below}` stands above every context"));
                    shell.or_else(|| both.and_then(|(above, below)| self.order(&above, &below)))
                } else {
                    Some(format!("the path leaves the package `{package}`"))
                };
                faults.extend(why.map(|why| format!("{file}:{}: `{path}`: {why}", number + 1)));
            }
        }
        faults
    }

    /// Returns a fault for each folder right under `folder` that names no context and is not `beside`.
    fn unnamed(&self, files: &[&str], folder: &str, beside: &[String]) -> Vec<String> {
        let named: BTreeSet<&str> = files
            .iter()
            .filter_map(|file| {
                file.strip_prefix(&format!("{folder}/"))?
                    .split_once('/')
                    .map(|(name, _)| name)
            })
            .collect();
        let unnamed = named.into_iter().filter(|name| {
            !self
                .contexts
                .iter()
                .chain(beside)
                .any(|known| known == name)
        });
        unnamed
            .map(|name| format!("{folder}/{name}: the folder names no context of the map"))
            .collect()
    }
}

/// Returns the path that `line` imports, in either quotes, by `from`, `import` or `import(`.
fn spoken(line: &str) -> Option<&str> {
    for marker in [" from ", "import ", "import("] {
        let Some((_, rest)) = line.split_once(marker) else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(quote @ ('"' | '\'')) = rest.chars().next() {
            return rest.get(1..)?.split_once(quote).map(|(path, _)| path);
        }
    }
    None
}

/// Returns the path that `path`, written in `file`, names from the repository's root.
fn joined(file: &str, path: &str) -> String {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}
