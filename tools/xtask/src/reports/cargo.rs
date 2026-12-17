// SPDX-License-Identifier: Apache-2.0
//! Reads cargo: the messages of rustc, clippy and rustdoc, cargo's own lints, and the tests that fail.
//!
//! What a message becomes is from <https://github.com/multistable/munus> at 5ab447bd31afb14566779abdb615758c324d802e, by The munus Authors.

use serde_json::Value;

use super::{Told, number, place};

/// How the help opens that says nothing of the fix: with an address, with a guide, or with how to suppress the lint.
const NO_FIX: [&str; 3] = [
    "for further information",
    "The following guide",
    "to override `-D ",
];

/// Returns each fault that cargo, or what it ran, named.
pub(super) fn read(stdout: &str, stderr: &str) -> Vec<Told> {
    let messages = stdout.lines().filter_map(message);
    let lints = stderr.split("error: ").filter_map(lint);
    messages
        .chain(lints)
        .chain(stdout.split("\n---- ").filter_map(test))
        .collect()
}

/// Reads a compiler's error, one line of JSON. A warning is no fault: where it should be, the command denies it.
fn message(line: &str) -> Option<Told> {
    let said: Value = serde_json::from_str(line).ok()?;
    let message = said.get("message")?;
    let code = message.pointer("/code/code").and_then(Value::as_str);
    let primary = |span: &&Value| span["is_primary"] == true;
    let at = match message["spans"].as_array()?.iter().find(primary) {
        Some(span) => (span["file_name"].as_str()?, number(&span["line_start"])?),
        // With neither a place nor a code, it is the sum of the others.
        None => (code.and(said.pointer("/target/src_path")?.as_str())?, 1),
    };
    let rule = match code.map(|code| code.split_once("::").ok_or(code)) {
        Some(Ok((tool, name))) => format!("{tool}/{name}"),
        Some(Err(name)) => format!("rustc/{name}"),
        None => "rustc".to_owned(),
    };
    let fix = message["children"].as_array()?.iter().find_map(help);
    let told = Told::new(
        Some(rule),
        Some(at),
        message["message"].as_str()?,
        fix.as_deref(),
    );
    (message["level"] == "error").then_some(told)
}

/// Returns the help that says what to change, with the code that it suggests where that is one piece.
fn help(child: &Value) -> Option<String> {
    let says = child["message"].as_str()?;
    if child["level"] != "help" || NO_FIX.iter().any(|opening| says.starts_with(opening)) {
        return None;
    }
    let spans = child["spans"].as_array()?.iter();
    let mut pieces = spans.filter_map(|span| span["suggested_replacement"].as_str());
    Some(match (pieces.next(), pieces.next()) {
        (Some(one), None) if !says.contains(one) => format!("{says}: `{}`", one.trim()),
        _ => says.to_owned(),
    })
}

/// Reads an error of cargo's own, which is a lint where it names a manifest. Cargo names the lint on the first such error alone.
fn lint(block: &str) -> Option<Told> {
    let mut lines = block.lines().map(str::trim_start);
    let heading = lines.next()?;
    let after = |mark| lines.clone().find_map(|line| line.strip_prefix(mark));
    let name = after("= note: `cargo::").and_then(|note| note.split('`').next());
    let rule = name.map_or("cargo".to_owned(), |name| format!("cargo/{name}"));
    Some(Told::new(
        Some(rule),
        Some(place(after("--> ")?)?),
        heading,
        after("help: "),
    ))
}

/// Reads a test that failed: a block that opens with its name. An example in the documentation is named by its place.
fn test(block: &str) -> Option<Told> {
    let (name, said) = block.split_once(" stdout ----\n")?;
    let example = name.trim_end_matches(')').split_once(" (line ");
    let example = example.and_then(|(of, line)| Some((of.split(" -").next()?, line.parse().ok()?)));
    let panicked = said.split_once(" panicked at ");
    let at = panicked.or_else(|| said.split_once(" as expected at "));
    let at = example.or_else(|| place(at?.1));
    let why = panicked.and_then(|(_, after)| after.split_once('\n'));
    let why = why.map_or(said, |(_, why)| why).trim_start().lines();
    let why = why.take_while(|line| !line.is_empty() && !line.starts_with("note: run"));
    Some(Told::test(name, at, why))
}
