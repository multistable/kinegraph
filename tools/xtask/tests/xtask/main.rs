// SPDX-License-Identifier: Apache-2.0
//! The built tool, run in repositories of the tests' own: what it says of a check, and how it ends.

#[cfg(test)]
mod doctor;
#[cfg(test)]
mod guides;
#[cfg(test)]
mod land;
#[cfg(test)]
mod map;
#[cfg(test)]
mod planted;
#[cfg(test)]
mod publishing;
#[cfg(test)]
mod pushes;
#[cfg(test)]
mod reports;
#[cfg(test)]
mod scans;
#[cfg(test)]
mod sizes;
#[cfg(test)]
mod tree;
#[cfg(test)]
mod verdict;
#[cfg(test)]
mod words;
#[cfg(test)]
mod workflow;

#[cfg(test)]
use crate::tree::Tree;
#[cfg(test)]
use nix::{
    errno::Errno,
    sys::signal::{Signal, kill},
    unistd::Pid,
};

/// Two members. The tool of `zebra` names the files of `found.txt` and ends badly; those of `ant` print the same, and are content.
#[cfg(test)]
const MEMBERS: &str = r#"
[member.zebra]
holds = "A member."
[member.zebra.check.layout]
run = "sh says.sh found.txt 1 1"
report = "files"
fix = "run `{code}`"
[member.ant]
holds = "Another."
[member.ant.check.layout]
run = "sh says.sh found.txt 0 1"
report = "files"
fix = "lay it out"
[member.ant.check.tests]
run = "sh says.sh found.txt 0 1"
kind = "test"
report = "files"
fix = "mend it"
"#;

/// A fault is one line in each form, with the rule, the place, what is wrong and what to do.
///
/// Scenario: both members are checked once for each form. The file that is found has a name that holds what GitHub's commands reserve.
///
/// Expected behavior:
/// - each run exits 1 and prints that one fault: in words, as JSON by its fields, and as GitHub's command with the reserved characters escaped;
/// - standard error says what each command came to, where all that a tool with a fault printed is, and the sum.
#[test]
fn a_fault_is_one_line_in_each_form() {
    let tree = Tree::new("forms", MEMBERS);
    tree.write("found.txt", "{root}/b, c%.txt\n");
    let says = "The file is not laid out as its tool lays it out.";
    let text = format!("[layout] b, c%.txt:1: {says} — fix: Run `layout`.\n");
    let json = format!(
        r#"{{"path":"b, c%.txt","line":1,"rule":"layout","message":"{says}","fix":"Run `layout`."}}"#
    ) + "\n";
    let github = "::error file=b%2C c%25.txt,line=1,title=layout::";
    let github = format!("{github}{}", text.replace('%', "%25"));

    for (form, line) in [("text", text), ("json", json), ("github", github)] {
        let said = tree.xtask(&format!("verify --format {form}"));

        assert_eq!((said.exit, said.out), (Some(1), line));
        assert!(said.err.contains("note: zebra/layout: 1 finding, "));
        assert!(
            said.err
                .contains(" s; `target/xtask/zebra-layout.log` may hold more\n")
        );
        let sum = "verify: 1 finding and no failed tool in 3 commands, the checks of zebra, ant, ";
        assert!(said.err.contains(sum), "{}", said.err);
    }
}

/// The words choose which checks run, and a tool that is content finds nothing, whatever it prints.
///
/// Scenario: the member whose tools are content is checked alone, whole and then fast.
///
/// Expected behavior:
/// - both runs exit 0 and print nothing on standard output;
/// - the first says that it ran both checks, and the second that it ran the one that is no test.
#[test]
fn the_words_choose_which_checks_run() {
    let tree = Tree::new("chosen", MEMBERS);
    tree.write("found.txt", "{root}/b.txt\n");
    let sums = [
        ("verify --member ant", "in 2 commands, the checks of ant, "),
        (
            "verify --fast --member ant",
            "in 1 command, the lints of ant, ",
        ),
    ];
    for (line, sum) in sums {
        let said = tree.xtask(line);

        assert_eq!((said.exit, said.out), (Some(0), String::new()));
        assert!(said.err.contains(sum), "{}", said.err);
    }
}

/// Words that ask for nothing are refused, and so is a list of members that cannot be read: neither passes as a clean run.
///
/// Scenario: an unknown command, option, form and member, and an option without its value; the checks that are no test, where each is one; then a `members.toml` with a key that is none; then no word at all.
///
/// Expected behavior:
/// - each of the first exits 2, prints nothing on standard output, and names what is not understood, or says that nothing was checked;
/// - no word lists the commands, and exits 0.
#[test]
fn words_that_ask_for_nothing_are_refused() {
    let tree = Tree::new("refused", MEMBERS);
    let refused = |line: &str, why: &str| {
        let said = tree.xtask(line);
        assert_eq!((said.exit, said.out), (Some(2), String::new()), "{line}");
        assert!(said.err.contains(why), "{line}: {}", said.err);
    };
    refused("verfy", "`verfy` is no command");
    refused("verify --quick", "`verify` takes no `--quick`");
    refused("verify --format xml", "`--format` takes no `xml`");
    refused(
        "verify --member bee",
        "`bee` is no member: the members are `zebra`, `ant`",
    );
    refused("verify --member", "`--member` takes a value");
    let tests = MEMBERS.replace("kind = \"test\"\n", "");
    let tests = tests.replace("report =", "kind = \"test\"\nreport =");
    tree.write("members.toml", &tests);
    refused("verify --fast", "Nothing was checked: `--fast` leaves out");
    tree.write("members.toml", &MEMBERS.replace("kind =", "kin ="));
    refused("verify", "`tests`: unknown field `kin`");

    let listed = tree.xtask("");
    assert_eq!(listed.exit, Some(0));
    assert!(listed.out.contains("\ncargo xtask verify "));
}

/// The two commands of the tree's shape read each file that git lists and that is there, committed or not, and refuse what they cannot read.
///
/// Scenario: a tree is asked before it is a repository. Then one commit holds a folder of 16 files of code, one of them a `.tsx` and one named beyond ASCII; a folder of 15; a folder of 16, of which one is then deleted; a workspace's manifest; and three crates, which take the workspace's lints, refuse them, and say nothing of them. A folder of 16 is added and not committed.
///
/// Expected behavior:
/// - outside a repository, for a folder that is not there, and with no number, a command exits 2 and names no fault;
/// - `folders` names the two folders that hold 16 files, and `lints` the two crates that do not take the lints, and no other.
#[test]
fn the_shape_is_read_from_the_files_that_git_lists_and_that_are_there() {
    let tree = Tree::new("shape", "");
    let said = |line: &str| {
        let said = tree.xtask(line);
        (said.exit, said.out)
    };
    assert_eq!(said("folders 15 ."), (Some(2), String::new()));
    let code = |folder: &str, files: usize| {
        (0..files).for_each(|n| tree.write(&format!("{folder}/{n}.py"), ""));
    };
    code("full", 14);
    code("even", 15);
    code("gone", 16);
    tree.write("full/page.tsx", "");
    tree.write("full/\u{e9}.py", "");
    let package = "[package]\nname = \"a\"\n[lints]\nworkspace = ";
    tree.write("Cargo.toml", "[workspace]\n");
    tree.write("on/Cargo.toml", &format!("{package}true\n"));
    tree.write("off/Cargo.toml", &format!("{package}false\n"));
    tree.write("bare/Cargo.toml", "[package]\nname = \"a\"\n");
    tree.run("git init --quiet");
    tree.run("git add .");
    assert_eq!(tree.run("git commit --quiet --message all").exit, Some(0));
    tree.run("rm gone/0.py");
    code("new", 16);

    let full = |folder: &str| {
        format!("[ERROR] {folder}: the folder holds 16 files of code, and may hold 15\n")
    };
    assert_eq!(said("folders 15 ."), (Some(1), full("full") + &full("new")));
    let loose = |folder: &str| {
        format!("[ERROR] {folder}/Cargo.toml: the crate does not take the workspace's lints\n")
    };
    assert_eq!(said("lints ."), (Some(1), loose("bare") + &loose("off")));
    for line in ["folders x .", "folders 15 none", "lints none"] {
        assert_eq!(said(line), (Some(2), String::new()), "{line}");
    }
}

/// The tool's own commands still start once another file stands in the tool's place, as one does when Rust's tests have built the tool again.
///
/// Scenario: on Linux, where a running program no longer names its file once that is replaced, a copy of the tool checks a member. The first check puts a new file in the copy's place, and the second runs `xtask`.
///
/// Expected behavior:
/// - both commands run, no tool fails, and the run exits 0.
#[cfg(target_os = "linux")]
#[test]
fn the_tool_starts_itself_once_its_file_is_replaced() {
    let check = |name: &str, run: &str| {
        format!("[member.one.check.{name}]\nrun = \"{run}\"\nreport = \"files\"\nfix = \"x\"\n")
    };
    let checks = check("first", "sh swap.sh") + &check("second", "xtask");
    let tree = Tree::new("replaced", &format!("[member.one]\nholds = \"\"\n{checks}"));
    tree.write("swap.sh", "cp tool new && mv new tool\n");
    tree.run(&format!("cp {} tool", env!("CARGO_BIN_EXE_xtask")));

    let said = tree.run("tool verify");

    assert_eq!(said.exit, Some(0), "{}", said.err);
    assert!(
        said.err.contains("no failed tool in 2 commands"),
        "{}",
        said.err
    );
}

/// A check that runs for its limit is stopped with all that it started, and a program that outlives its check holds nothing.
///
/// Scenario: a `kill` that ends nothing stands first on the path. One member's check names a test, prints a line of 250 characters and one of JSON, starts a program that sleeps, and sleeps itself, with a limit of 1 second; another member's check, with no limit, starts a program that sleeps and ends at once. Each sleeping program writes its number to a file.
///
/// Expected behavior:
/// - the run ends within seconds, exits 1, and its one finding names the check, its limit and the last lines that it printed, each cut to 200 characters, with no JSON and no empty stream;
/// - the program that the stopped check started is ended too.
#[test]
fn a_check_past_its_limit_is_stopped_with_all_that_it_started() {
    let check = |member: &str, run: &str, limit: &str| {
        format!(
            "[member.{member}]\nholds = \"\"\n[member.{member}.check.test]\nrun = \"{run}\"\n{limit}report = \"files\"\nfix = \"x\"\n"
        )
    };
    let members = check("one", "sh waits.sh", "limit = 1\n") + &check("two", "sh leaves.sh", "");
    let tree = Tree::new("limit", &members);
    tree.write(
        "waits.sh",
        "echo started the_slow_test\nprintf '%0250d\\n' 0\necho '{\"reason\":\"x\"}'\nsleep 60 &\necho $! > waits.pid\nsleep 60\n",
    );
    tree.write("leaves.sh", "sleep 60 &\necho $! > leaves.pid\n");
    // A `kill` that ends nothing stands first on the path: the stop needs no program.
    tree.write("kill", "exit 0\n");
    tree.run("chmod +x kill");

    let said = tree.xtask("verify");

    let took = said.err.trim_end().rsplit(", ").next().unwrap();
    assert!(
        took.trim_end_matches(" s").parse::<f64>().unwrap() < 20.0,
        "{}",
        said.err
    );
    assert_eq!(said.exit, Some(1), "{}", said.err);
    let wide = "0".repeat(200);
    assert_eq!(
        said.out,
        format!(
            "[limit] one:1: `sh waits.sh` ran for its limit of 1 s, and was stopped. The last lines that it printed: started the_slow_test / {wide}. — fix: Read `target/xtask/one-test.log` for what waits without end, and correct it; raise the check's `limit` in `members.toml` only where it needs more time.\n"
        )
    );
    let pid = |file: &str| Pid::from_raw(tree.read(file).trim().parse().unwrap());
    // A signal ends a program a moment after it is sent, so its end is waited for, 5 s at most.
    let ended = (0..250).any(|_| {
        if kill(pid("waits.pid"), None) == Err(Errno::ESRCH) {
            return true;
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "a non-child's death sends no event; polled for 5 s at most"
        )]
        std::thread::sleep(std::time::Duration::from_millis(20));
        false
    });
    assert!(
        ended,
        "the program that the stopped check started still runs"
    );
    kill(pid("leaves.pid"), Signal::SIGKILL).unwrap();
}

/// A tool that could not judge is never a pass, and never a finding.
///
/// Scenario: a check whose program does not exist; one that ends badly and names no fault; one whose packages cannot be made ready; and the second again, beside one that finds a file.
///
/// Expected behavior:
/// - the first three exit 2, print nothing on standard output, and say which tool failed and what to do;
/// - the second names the file that holds all that the tool printed, and the third does not run the check;
/// - the last exits 1, since a finding outranks a failed tool, and still says which tool failed.
#[test]
fn a_tool_that_could_not_judge_is_a_failed_tool() {
    let keys = "report = \"files\"\nfix = \"lay it out\"\n";
    let check =
        |name: &str, run: &str| format!("[member.one.check.{name}]\nrun = \"{run}\"\n{keys}");
    let one = |check: &str| format!("[member.one]\nholds = \"\"\n{check}");
    let broken = check("layout", "sh says.sh said.txt 3 2");
    let tree = Tree::new("failed", "");
    tree.write("said.txt", "reading the files\nerror: no such rule\n\n");
    tree.write("found.txt", "{root}/b.txt\n");
    let fails = |members: &str, exit: i32, why: &str| {
        tree.write("members.toml", members);
        let said = tree.xtask("verify");
        assert_eq!(
            (said.exit, said.out.lines().count()),
            (Some(exit), usize::from(exit == 1))
        );
        assert!(said.err.contains(why), "{}", said.err);
    };

    fails(
        &one(&check("layout", "no-such-tool x")),
        2,
        "tool `no-such-tool` failed: It did not start: No such file or directory (os error 2). — fix: Install `no-such-tool`, and put it on `PATH`.",
    );
    fails(
        &one(&broken),
        2,
        "tool `sh` failed: `sh says.sh said.txt 3 2` ended with exit status: 3, and named no fault that can be read. Its last line: error: no such rule. — fix: Read `target/xtask/one-layout.log`, which holds all that it printed, and correct what stops it.",
    );
    assert!(
        tree.read("target/xtask/one-layout.log")
            .contains("reading the files\n")
    );
    let unready = format!("prepare = \"sh says.sh said.txt 1 2\"\n{broken}");
    fails(
        &one(&unready),
        2,
        "no finding and 1 failed tool in 1 command, the checks of one, ",
    );
    let both = broken.clone() + &check("other", "sh says.sh found.txt 1 1");
    fails(&one(&both), 1, "tool `sh` failed: ");
}

/// Findings are sorted, one that is said twice is printed once, and a person is shown the first 50.
///
/// Scenario: a check that names 60 files from the last to the first, the last of them twice; and a check of the next member that names the same.
///
/// Expected behavior:
/// - the text is the first 50 files in order, with the fix of the first check, and says that 10 more are left;
/// - JSON holds all 60, and so does `target/xtask/findings.jsonl` after the run in text.
#[test]
fn findings_are_sorted_and_a_person_is_shown_the_first() {
    let both = MEMBERS.replacen("found.txt 0 1", "found.txt 1 1", 1);
    let tree = Tree::new("many", &both);
    let files = (10..70).rev().chain([69]);
    let files: Vec<String> = files.map(|n| format!("{{root}}/{n}.txt")).collect();
    tree.write("found.txt", &files.join("\n"));

    let text = tree.xtask("verify");
    let counted = tree.read("target/xtask/findings.jsonl");
    let json = tree.xtask("verify --format json");

    assert_eq!(
        (text.out.lines().count(), json.out.lines().count()),
        (50, 60)
    );
    assert_eq!(counted, json.out);
    let first = text.out.lines().next().unwrap();
    assert!(first.starts_with("[layout] 10.txt:1: "), "{first}");
    assert!(first.ends_with(" — fix: Run `layout`."), "{first}");
    assert!(
        text.err
            .contains("note: 10 more; `--format json` prints every one")
    );
}

/// `explain` prints a rule of ours from its file, points to a tool's own page for a tool's rule, and refuses one that nothing names.
///
/// Scenario: a rule of ours in two languages, which passes a path by, a rule of ruff's and one of clippy's, as findings name them; then a word that no one has, and `board-colour`, a title that the check `boards` of `ui` gives in this repository. The test's tree holds no member, and knows `board-colour` no better than the other word.
///
/// Expected behavior:
/// - ours prints each file's opening comment and message, with its help, and not the path that it passes by;
/// - ruff's and clippy's print where the tool explains them;
/// - each of the last two exits 2 and prints nothing, and says why and where its finding's mend and its program are.
#[test]
fn a_rule_is_explained_by_its_own_words() {
    let tree = Tree::new("explain", "");
    // REUSE-IgnoreStart
    let rule = "# SPDX-License-Identifier: Apache-2.0\n# Why it holds.\nid: a\nlanguage: rust\nmessage: |-\n  what is wrong\n    help: what to do\nignores:\n  - a.rs\nrule: { kind: x }\n";
    // REUSE-IgnoreEnd
    tree.write("tools/xtask/rules/a-rule.rust.yml", rule);
    tree.write("tools/xtask/rules/a-rule.python.yml", rule);
    tree.write("tools/xtask/rules/a-rule-more.rust.yml", rule);
    let said = |rule: &str| {
        let said = tree.xtask(&format!("explain {rule}"));
        (said.exit, said.out)
    };

    let printed = |language: &str| {
        format!(
            "tools/xtask/rules/a-rule.{language}.yml:\n  Why it holds.\n  message: |-\n    what is wrong\n      help: what to do\n"
        )
    };
    assert_eq!(
        said("ast-grep/a-rule"),
        (Some(0), printed("python") + &printed("rust"))
    );
    assert_eq!(
        said("ruff/T201"),
        (
            Some(0),
            "`uv run --directory python ruff rule T201` explains it\n".to_owned()
        )
    );
    assert_eq!(
        said("clippy/unwrap_used"),
        (
            Some(0),
            "https://rust-lang.github.io/rust-clippy/stable/index.html#unwrap_used\n".to_owned()
        )
    );
    for word in ["no-rule", "board-colour"] {
        let refused = tree.xtask(&format!("explain {word}"));
        let why = format!(
            "xtask: `{word}` is no rule of `tools/xtask/rules` and of no tool that `explain` knows — fix: If a check of `members.toml` printed it, the finding's fix is its mend, and the check's `run` names the program that printed it; otherwise give the rule as a finding names it, such as `ruff/T201` or `closed-set`.\n"
        );
        assert_eq!(
            (refused.exit, refused.out, refused.err),
            (Some(2), String::new(), why)
        );
    }
}

/// Each member's packages are made ready in turn, never two at once, before any check runs.
///
/// Scenario: two members whose `prepare` each writes a line as it starts and one as it ends, with a pause between them, and a check that passes.
///
/// Expected behavior:
/// - `verify` exits 0, and the lines come in pairs: each member's end follows its own start, with no other between them.
#[test]
fn packages_are_made_ready_in_turn() {
    let member = |name: &str| {
        format!(
            "[member.{name}]\nholds = \"\"\nprepare = \"sh turn.sh {name}\"\n[member.{name}.check.layout]\nrun = \"true\"\nreport = \"cases\"\nfix = \"x\"\n"
        )
    };
    let tree = Tree::new("turns", &(member("one") + &member("two")));
    tree.write(
        "turn.sh",
        "echo \"start $1\" >> turns.log\nsleep 0.3\necho \"end $1\" >> turns.log\n",
    );

    let said = tree.xtask("verify");

    assert_eq!(said.exit, Some(0), "{}", said.err);
    let turns = tree.read("turns.log");
    let lines: Vec<&str> = turns.lines().collect();
    assert_eq!(lines.len(), 4, "{turns}");
    for pair in lines.chunks(2) {
        let name = pair[0].strip_prefix("start ").unwrap();
        assert_eq!(pair[1], format!("end {name}"), "{turns}");
    }
}
