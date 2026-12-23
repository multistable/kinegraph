// SPDX-License-Identifier: Apache-2.0
//! The map's judgment of the workspace's crates: each crate's place, each import that the map refuses, and each line of `imports-also` that allows nothing that it names, at its line of the map.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{FILE, Map, Place};

/// The row whose crates alone take a line of `imports-also`, the command line's: a pack is built as anyone's pack is, and a row below `contexts` imports no context whatever a line says.
const CLI: &str = "cli";

impl Map {
    /// Returns the faults of the workspace's crates under `crates/`: a crate at no place, an import that the map refuses, and a line of `imports-also` in the map's `text` that allows nothing it names. A dependency of tests alone is not read.
    pub(super) fn crates(&self, metadata: &Value, text: &str) -> Vec<String> {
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

    /// Returns why the map refuses that the crate `named`, by its folder under `crates/`, at `from`, imports `to`, or nothing where it allows it.
    fn refused(&self, named: &str, from: &Place<'_>, to: &Place<'_>) -> Option<String> {
        let rank = |list: &[String], name: &str| list.iter().position(|listed| listed == name);
        let context = to
            .part
            .map(|(context, _)| context)
            .filter(|_| from.row == CLI);
        let also = context.filter(|context| {
            self.imports_also
                .get(named)
                .is_some_and(|contexts| contexts.get_ref().iter().any(|listed| listed == context))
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

    /// Returns the faults of `imports-also`, each at the line of the map's `text` where TOML read its list: a line for a crate of a row other than `cli`; one that names no crate of `held`, each by its folder under `crates/` with the contexts that it imports; one that names no context; and a name that is no context of the map, or a context of which the crate imports no crate, whose mend is to remove the line where every name of it is refused, and the name otherwise. A name written twice allows what it allows once.
    fn also(&self, held: &BTreeMap<String, BTreeSet<String>>, text: &str) -> Vec<String> {
        let mut faults = Vec::new();
        for (named, contexts) in &self.imports_also {
            let before = text.get(..contexts.span().start).unwrap_or_default();
            let at = format!("{FILE}:{}", before.matches('\n').count() + 1);
            let contexts = contexts.get_ref();
            if named.split('/').next() != Some(CLI) {
                faults.push(format!("{at}: `imports-also` names `{named}`, and only a crate of `{CLI}` takes a line of it; remove the line"));
                continue;
            }
            let Some(imported) = held.get(named) else {
                faults.push(format!("{at}: `imports-also` names `{named}`, which is the folder of no crate of the workspace; write a crate's folder under `crates/`, or remove the line"));
                continue;
            };
            if contexts.is_empty() {
                faults.push(format!(
                    "{at}: `imports-also` names no context for `{named}`; remove the line"
                ));
                continue;
            }
            let mut names: Vec<&String> = Vec::new();
            for context in contexts {
                if !names.contains(&context) {
                    names.push(context);
                }
            }
            let refused: Vec<(&String, bool)> = (names.iter())
                .filter(|context| !imported.contains(context.as_str()))
                .map(|context| (*context, self.contexts.contains(context)))
                .collect();
            let mend = if refused.len() == names.len() {
                "remove the line"
            } else {
                "remove the name"
            };
            for (context, known) in refused {
                faults.push(if known {
                    format!("{at}: `imports-also` names `{context}` for `{named}`, which imports no crate of `{context}`; {mend}")
                } else {
                    format!("{at}: `imports-also` names `{context}` for `{named}`, and it is no context of the map; name a context of `contexts`, or {mend}")
                });
            }
        }
        faults
    }
}
