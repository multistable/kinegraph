// SPDX-License-Identifier: Apache-2.0
//! Reads what each tool prints of a fault: the one place that knows the tools' own forms. A line that is of no fault is passed over.

mod cargo;

use serde::Deserialize;
use serde_json::Value;

use crate::tool::Printed;

/// What is wrong with a generated file that its generator would write otherwise.
const STALE: &str = "the file is not what its generator writes now";

/// The form of what a check prints.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Report {
    /// Cargo's: the compilers' messages as JSON, cargo's own lints, and the tests that fail.
    Cargo,
    /// Cargo-deny's, as JSON.
    CargoDeny,
    /// `FAIL: <case>`, and Helm's `[ERROR] <path>: <what>`, which the chart's own check prints too.
    Cases,
    /// A unified diff, from a generated file to what its generator writes now.
    Diff,
    /// A line for each file that its tool would write otherwise: its path, whole or from `at`, or the repository's own `stale <path>: <what to do>`.
    Files,
    /// GitHub's workflow commands, as ruff, oxlint, ast-grep and vitest print them, and as a member's own program may, where `members.toml` gives its check this form.
    Github,
    /// Import-linter's: the imports that a contract refuses, and the modules that it does not list.
    ImportLinter,
    /// Pyright's JSON.
    Pyright,
    /// Pytest's, with `--tb=short`.
    Pytest,
    /// The TypeScript compiler's.
    Tsc,
}

/// What a tool says of one fault.
pub(crate) struct Told {
    /// The rule, after the name of the tool, such as `ruff/T201`; none where the check has one rule.
    pub(crate) rule: Option<String>,
    /// The file, as the tool names it, and the line.
    pub(crate) place: Option<(String, u32)>,
    /// What is wrong.
    pub(crate) message: String,
    /// What to do, where the tool says it.
    pub(crate) fix: Option<String>,
}

impl Report {
    /// Returns each fault that the tool named, in its order.
    pub(crate) fn read(self, printed: &Printed) -> Vec<Told> {
        let stdout = printed.stdout.as_str();
        let each = |read: fn(&str) -> Option<Told>| stdout.lines().filter_map(read).collect();
        match self {
            Self::Cargo => cargo::read(stdout, &printed.stderr),
            Self::CargoDeny => printed.stderr.lines().filter_map(denied).collect(),
            Self::Cases => each(case),
            Self::Diff => diff(stdout),
            Self::Files => each(file),
            Self::Github => each(command),
            Self::ImportLinter => each(import),
            Self::Pyright => pyright(stdout),
            Self::Pytest => pytest(stdout),
            Self::Tsc => each(tsc),
        }
    }
}

impl Told {
    /// Returns a fault.
    fn new(
        rule: Option<String>,
        at: Option<(&str, u32)>,
        message: &str,
        fix: Option<&str>,
    ) -> Self {
        let place = at.map(|(path, line)| (path.to_owned(), line));
        let (message, fix) = (message.to_owned(), fix.map(str::to_owned));
        Self {
            rule,
            place,
            message,
            fix,
        }
    }

    /// Returns the fault of a test that failed, with the first three lines of `why`.
    fn test<'a>(name: &str, at: Option<(&str, u32)>, why: impl Iterator<Item = &'a str>) -> Self {
        let why = why.take(3).collect::<Vec<_>>().join(" ");
        Self::new(None, at, &format!("the test `{name}` failed: {why}"), None)
    }
}

/// Reads `<path>:<line>`, and passes over what follows it.
fn place(text: &str) -> Option<(&str, u32)> {
    let mut parts = text.split(':');
    Some((parts.next()?.trim(), parts.next()?.parse().ok()?))
}

/// Reads a line's number.
fn number(value: &Value) -> Option<u32> {
    value.as_u64()?.try_into().ok()
}

/// Reads a case that does not hold, or an error of Helm's.
fn case(line: &str) -> Option<Told> {
    if let Some(name) = line.strip_prefix("FAIL: ") {
        return Some(Told::test(name, None, std::iter::once("it does not hold")));
    }
    let (path, message) = line.strip_prefix("[ERROR] ")?.split_once(": ")?;
    // A fault may name its line after its path.
    let at = path
        .rsplit_once(':')
        .and_then(|(file, line)| Some((file, line.parse().ok()?)));
    Some(Told::new(
        None,
        Some(at.unwrap_or((path, 1))),
        message,
        None,
    ))
}

/// Reads an error of cargo-deny's: of a crate, which the lock file holds, or of a line of its settings that no crate meets.
fn denied(line: &str) -> Option<Told> {
    let said: Value = serde_json::from_str(line).ok()?;
    let said = said.get("fields")?;
    let label = said["labels"].as_array()?.last()?;
    let mut message = format!("{}: {}", said["message"].as_str()?, label["span"].as_str()?);
    let mut at = ("deny.toml", number(&label["line"])?);
    if let Some(of) = said.pointer("/graphs/0/Krate") {
        let of = format!("{} {}", of["name"].as_str()?, of["version"].as_str()?);
        (message, at) = (format!("`{of}`: {message}"), ("Cargo.lock", 1));
    }
    let rule = format!("cargo-deny/{}", said["code"].as_str()?);
    (said["severity"] == "error").then(|| Told::new(Some(rule), Some(at), &message, None))
}

/// Reads a file that its tool would write otherwise. A path that is not whole is told from a tool's other words by its having no space.
fn file(line: &str) -> Option<Told> {
    let Some(stale) = line.strip_prefix("stale ") else {
        let path = |line: &&str| line.starts_with('/') || !line.is_empty() && !line.contains(' ');
        let path = Some(line).filter(path)?;
        let message = "the file is not laid out as its tool lays it out";
        return Some(Told::new(None, Some((path, 1)), message, None));
    };
    let (path, fix) = stale.split_once(": ")?;
    Some(Told::new(None, Some((path, 1)), STALE, Some(fix)))
}

/// Reads the first line at which each part of a diff differs.
fn diff(stdout: &str) -> Vec<Told> {
    let (mut told, mut path, mut at) = (Vec::new(), "", None);
    for text in stdout.lines() {
        if let Some(old) = text.strip_prefix("--- ") {
            path = old;
        } else if let Some(part) = text.strip_prefix("@@ -") {
            at = part.split(',').next().and_then(|start| start.parse().ok());
        } else if text.starts_with(' ') {
            at = at.map(|line: u32| line + 1);
        } else if let Some(line) = at.take() {
            told.push(Told::new(None, Some((path, line)), STALE, None));
        }
    }
    told
}

/// Reads the workflow command of an error. Ruff titles it `ruff (<code>)`, and says the place and the code again before the message, and its help after. Oxlint titles it `<plugin>(<rule>)`, or `oxlint` where the fault is of no rule, such as a suppression that silences nothing, and says the place again before the message, which is read after the first `: `, so that a path that held one would leave the rest of the place in the message. Ast-grep titles it by the rule's id, `<rule>.<language>`, and the repository's own programs by the rule's word alone; both say its help after the message. Vitest titles it by the test, after the file and a space, by the file alone where it failed as a whole, and `Unhandled error` where no test caught the error.
fn command(line: &str) -> Option<Told> {
    // What GitHub's form escapes, in a message and in a property. The percent sign comes last, so that what it gives is not read again.
    let plain = |text: &str| {
        let text = text.replace("%0D", "\r").replace("%0A", "\n");
        let text = text.replace("%3A", ":").replace("%2C", ",");
        text.replace("%25", "%")
    };
    let (properties, text) = line.strip_prefix("::error ")?.split_once("::")?;
    let properties = format!(",{properties}");
    // Ruff leaves a comma in a path as it is, so a value ends where the next name begins, and a path that holds a comma and then one of these names is cut there.
    let property = |name| {
        let (_, value) = properties.split_once(name)?;
        let names = [",title=", ",file=", ",line=", ",col", ",end"];
        let cut = names.iter().fold(value, |value, name| {
            value.split_once(name).map_or(value, |(before, _)| before)
        });
        Some(plain(cut))
    };
    let (title, file, text) = (property(",title=")?, property(",file=")?, plain(text));
    let at = Some((file.as_str(), property(",line=")?.parse().ok()?));
    let named = title.strip_suffix(')').and_then(|it| it.split_once('('));
    let (rule, before) = match (named, title.as_str()) {
        // Ruff says the code after its place and `: `, and its path may hold the code too, as a folder named for it does.
        (Some(("ruff ", code)), _) => (format!("ruff/{code}"), format!(": {code}")),
        // The page of the rule, and a suppression, know `react-perf` as `react_perf`.
        (Some((plugin, rule)), _) if !plugin.contains(' ') => (
            format!("oxlint/{}/{rule}", plugin.replace('-', "_")),
            ": ".to_owned(),
        ),
        (None, "oxlint") => (title, ": ".to_owned()),
        // A title that holds no space and ends in one of ast-grep's languages is that tool's rule, and one that holds no space and no dot is a rule's word of its own. Any other is a test's: vitest titles a file that failed as a whole by the file's name, a test by that name, ` > ` and the test's own, which may end as a sheet's name does, and an error that no test caught `Unhandled error`.
        (None, title)
            if !title.contains(' ')
                && let Some((rule, "python" | "rust" | "typescript" | "css")) =
                    title.rsplit_once('.') =>
        {
            (format!("ast-grep/{rule}"), String::new())
        }
        (None, title) if !title.contains([' ', '.']) => (title.to_owned(), String::new()),
        _ => return Some(Told::test(&title, at, text.lines().take(1))),
    };
    let (_, said) = text.split_once(before.as_str())?;
    // The help is the last line, where it opens with `help: ` after its indent, which ast-grep deepens by the indent of the line that it matched. Every line before it is the message, even one that opens with `help: `, as a message that quotes a file's text may hold.
    let help = said
        .rsplit_once('\n')
        .and_then(|(message, last)| Some((message, last.trim_start().strip_prefix("help: ")?)));
    let (message, help) = help.unzip();
    let message = message.unwrap_or(said).trim_start_matches([':', ' ']);
    let own = "correct the line, or take out the suppression that it is";
    let help = help.or((rule == "oxlint").then_some(own));
    Some(Told::new(Some(rule), at, message, help))
}

/// Reads an import that goes against the order, `- <module> -> <module> (l.<line>)`, or a module that the order lacks, `- <module>`. The module's file is said as if it were no folder.
fn import(line: &str) -> Option<Told> {
    let said = line.strip_prefix("- ")?;
    let (module, at, message) = match said.split_once(" -> ") {
        Some((module, to)) => {
            let (to, lines) = to.split_once(" (l.")?;
            let at = lines.split([',', ')']).next()?.parse().ok()?;
            let message = format!("the module imports `{to}`, which is not below it");
            (module, at, message)
        }
        None => (said, 1, "the order does not list the module".to_owned()),
    };
    let path = format!("{}.py", module.replace('.', "/"));
    Some(Told::new(None, Some((&path, at)), &message, None))
}

/// Reads pyright's errors. It counts lines from 0.
fn pyright(stdout: &str) -> Vec<Told> {
    let said: Value = serde_json::from_str(stdout).unwrap_or_default();
    let error = |one: &Value| {
        let rule = one["rule"]
            .as_str()
            .map_or(String::new(), |rule| format!("/{rule}"));
        let line = number(one.pointer("/range/start/line")?)?;
        let at = Some((one["file"].as_str()?, line + 1));
        Some(Told::new(
            Some(format!("pyright{rule}")),
            at,
            one["message"].as_str()?,
            None,
        ))
    };
    let all = said.get("generalDiagnostics").and_then(Value::as_array);
    let errors = all
        .into_iter()
        .flatten()
        .filter(|one| one["severity"] == "error");
    errors.filter_map(error).collect()
}

/// Reads each test, fixture and file of tests that failed: a block that opens with its name between underscores. Its place is the first in the repository, which is the test's own where what fails is a helper.
fn pytest(stdout: &str) -> Vec<Told> {
    let title = |line: &&str| line.starts_with("__") && line.ends_with("__");
    let lines: Vec<&str> = stdout.lines().collect();
    let names = lines.iter().copied().filter(title);
    let blocks = names.zip(lines.split(title).skip(1));
    let told = blocks.map(|(name, block)| {
        let block = block.iter().copied();
        let mut frames = block
            .clone()
            .filter(|line| !line.starts_with('/') && line.contains(": in "));
        let why = block.filter_map(|line| line.strip_prefix("E  ").map(str::trim));
        let why = why.filter(|line| !line.is_empty());
        Told::test(name.trim_matches(['_', ' ']), frames.find_map(place), why)
    });
    told.collect()
}

/// Reads an error of the TypeScript compiler, `<path>(<line>,<column>): error TS<code>: <what>`. One of its settings names no file.
fn tsc(line: &str) -> Option<Told> {
    let (before, after) = line.split_once("error TS")?;
    let (code, message) = after.split_once(": ")?;
    let at = before
        .rsplit_once('(')
        .and_then(|(path, rest)| Some((path, rest.split(',').next()?.parse().ok()?)));
    Some(Told::new(Some(format!("tsc/TS{code}")), at, message, None))
}
