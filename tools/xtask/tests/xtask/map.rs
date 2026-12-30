// SPDX-License-Identifier: Apache-2.0
//! The map, held over a small workspace, a Python package and two TypeScript packages of a test's own.

use crate::tree::Tree;

/// Each crate, with the crates of the workspace that it imports.
const CRATES: [(&str, &[&str]); 25] = [
    ("packs/first", &["packs/two"]),
    ("packs/two", &[]),
    ("packs/reads", &["contexts/runs/domain/rule"]),
    ("contexts/rehearsals/domain/trial", &[]),
    (
        "hosts/top",
        &["utils/low", "contexts/runs/infrastructure/store"],
    ),
    ("utils/low", &[]),
    ("utils/beside", &["utils/low"]),
    ("utils/up", &["hosts/top"]),
    ("formats/words", &["utils/low"]),
    ("mechanisms/each", &["formats/words"]),
    (
        "sdk/kind",
        &["formats/words", "utils/low", "mechanisms/each"],
    ),
    (
        "contexts/runs/api/serve",
        &[
            "contexts/runs/domain/core",
            "contexts/runs/infrastructure/store",
            "contexts/graphs/domain/text",
        ],
    ),
    (
        "contexts/runs/domain/core",
        &["contexts/runs/api/serve", "contexts/runs/domain/rule"],
    ),
    ("contexts/runs/domain/rule", &[]),
    ("contexts/runs/infrastructure/store", &[]),
    (
        "contexts/graphs/domain/text",
        &["contexts/runs/domain/core"],
    ),
    (
        "contexts/intake/api/take",
        &["contexts/rehearsals/domain/trial"],
    ),
    ("contexts/access/domain/rights", &[]),
    ("contexts/access/infrastructure/keys", &[]),
    (
        "cli/settings",
        &[
            "contexts/access/domain/rights",
            "contexts/access/infrastructure/keys",
            "contexts/graphs/domain/text",
        ],
    ),
    ("cli/graphs", &["contexts/graphs/domain/text"]),
    ("cli/rehearsals", &["contexts/rehearsals/domain/trial"]),
    ("cli/leaf", &["cli/settings", "formats/words"]),
    ("cli/asks", &["contexts/runs/domain/rule"]),
    ("cli/bare", &[]),
];

/// The lines of `imports-also` that the test's map holds beside the repository's own: a crate that the workspace does not hold, its key in single quotes, and a crate of `cli` named by its path from the root, which is no folder under `crates/`, a crate with an empty line, its key written with an escape, so that no search of the text for the key finds it, a crate that does not import the one context that its line names, written twice, a crate that imports neither context that its line names, of which one is no context, and crates of rows other than `cli`: a pack that imports the context that its line names, a crate of `sdk`, and a crate of `utils`.
const ALSO: &str = "'cli/gone' = [\"runs\"]\n\"cli\\u002Fbare\" = []\n\"cli/asks\" = [\"graphs\", \"graphs\"]\n\"cli/leaf\" = [\"runs\", \"nowhere\"]\n\"packs/reads\" = [\"runs\"]\n\"sdk/kind\" = [\"runs\"]\n\"utils/low\" = [\"runs\"]\n\"crates/cli/leaf\" = [\"runs\"]\n";

/// Writes the workspace of [`CRATES`] into `tree`, with a crate at no place, and a crate that imports a host for its tests alone and one for its build.
fn workspace(tree: &Tree) {
    let mut members = Vec::new();
    for (folder, imports) in CRATES {
        let name = folder.rsplit('/').next().unwrap();
        let up = "../".repeat(folder.split('/').count() + 1);
        let imports: Vec<String> = imports
            .iter()
            .map(|to| {
                format!(
                    "{} = {{ path = \"{up}crates/{to}\" }}",
                    to.rsplit('/').next().unwrap()
                )
            })
            .collect();
        let imports = imports.join("\n");
        tree.write(&format!("crates/{folder}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[dependencies]\n{imports}"));
        tree.write(&format!("crates/{folder}/src/lib.rs"), "");
        members.push(format!("\"crates/{folder}\""));
    }
    tree.write(
        "crates/odd/one/Cargo.toml",
        "[package]\nname = \"one\"\nversion = \"0.0.0\"\nedition = \"2024\"\n",
    );
    tree.write("crates/odd/one/src/lib.rs", "");
    let top = "top = { path = \"../../hosts/top\" }";
    for (name, table) in [
        ("tested", "dev-dependencies"),
        ("built", "build-dependencies"),
    ] {
        tree.write(&format!("crates/utils/{name}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[{table}]\n{top}\n"));
        tree.write(&format!("crates/utils/{name}/src/lib.rs"), "");
        members.push(format!("\"crates/utils/{name}\""));
    }
    tree.write(
        "Cargo.toml",
        &format!(
            "[workspace]\nresolver = \"3\"\nmembers = [{}, \"crates/odd/one\"]\n",
            members.join(", ")
        ),
    );
}

/// The map refuses what imports upward or across its exceptions, a crate or folder at no place, and an order of Python's that is not its own, and allows the rest.
///
/// Scenario: the repository's own map, its line for `cli/settings` given `releases` too, with lines more under `imports-also`, over a workspace in which some crates import downward, one imports upward for its tests alone, and one of each kind imports where the map says no, a build's import, a pack's of a pack and the library's of a mechanism among them; a crate of `cli` that its map's line names with `access` and `releases` imports `access`, access's `infrastructure` and `graphs`, a crate of `cli` that no line names imports it and `formats`, and another imports `runs`; the lines more name a crate that the workspace does not hold, by a key in single quotes, a crate of `cli` by its path from the root, a crate of `cli` with no context, by a key written with an escape, a crate's one context that it does not import, written twice and refused once, a context that their crate does not import, a word that is no context, and crates of rows other than `cli`: a pack that imports the context that its line names, a crate of `sdk` and a crate of `utils`; a Python package whose order of `kinegraph.formats` swaps two contexts, between two contracts that name none, with a folder of its models named for none, then that order as the map's, then the swap again with the contract's `containers` written as one text, and with no contract that names `kinegraph.formats`; two TypeScript packages with an import down, an import up in double quotes and by `import(` in single ones, a context's import of the UI's shell in single quotes, one that leaves its package, a folder named for no context, the UI's shell, and a planted folder that the words leave out; and a contexts' page with a block above its map, and whose map swaps two contexts; then that page with no block, and no page; then no map, and a map that is not of its form.
///
/// Expected behavior:
/// - `map` exits 1, and prints each refused crate, import, folder and line of `imports-also` once, the line's at its line of the map, and nothing that the map allows: the library's import of plumbing, the named crate's import of `access`, and the import of the named crate by a crate of its row; a line's refused name is to be removed where another of its names stands, and the line where none does; a pack's import of a context is refused as before, with no word of `imports-also`; a named crate's import of a context's `infrastructure` is refused as before;
/// - between two contracts that name no context, the order of `kinegraph.formats` is the one judged: one that swaps two contexts is refused with the fault's text, and the map's passes;
/// - a contract whose `containers` is the one text `kinegraph.formats` is found and judged, and where no contract names it, the fault says so and gives the map's order;
/// - a page with no block under its heading, and no page, are each refused;
/// - without a map it exits 2, and says which file and what to do;
/// - with a map that is not of its form it exits 2, and says so and what to do.
#[test]
fn the_map_refuses_what_imports_against_it_and_allows_the_rest() {
    let tree = Tree::new("map", "");
    let map = include_str!("../../../../crates/map.toml").replace(
        "\"cli/settings\" = [\"access\"]\n",
        &format!("\"cli/settings\" = [\"access\", \"releases\"]\n{ALSO}"),
    );
    assert!(
        map.contains(ALSO),
        "the repository's map names no `cli/settings`"
    );
    let line = |key: &str| {
        let at = map.lines().position(|line| {
            [format!("\"{key}\""), format!("'{key}'")]
                .iter()
                .any(|quoted| line.starts_with(quoted))
        });
        format!("crates/map.toml:{}", at.unwrap() + 1)
    };
    tree.write("crates/map.toml", &map);
    workspace(&tree);
    let pyproject = |models: &str| {
        let top = "[[tool.importlinter.contracts]]\ntype = \"layers\"\ncontainers = [\"kinegraph\"]\nlayers = [\"sdk | client\", \"server\", \"formats\"]\n";
        let formats = format!(
            "[[tool.importlinter.contracts]]\ntype = \"layers\"\ncontainers = [\"kinegraph.formats\"]\nlayers = [\"(intake) | (rehearsals)\", {models}, \"(graphs)\", \"(access)\", \"describe\"]\n"
        );
        let after = "[[tool.importlinter.contracts]]\ntype = \"layers\"\ncontainers = [\"kinegraph.sdk\"]\nlayers = [\"worker\", \"serving\"]\n";
        format!("[tool.importlinter]\nroot_package = \"kinegraph\"\n{top}{formats}{after}")
    };
    tree.write(
        "python/pyproject.toml",
        &pyproject("\"(releases)\", \"(runs)\""),
    );
    tree.write("python/kinegraph/src/kinegraph/formats/describe.py", "");
    tree.write(
        "python/kinegraph/src/kinegraph/formats/runs/__init__.py",
        "",
    );
    tree.write(
        "python/kinegraph/src/kinegraph/formats/misc/__init__.py",
        "",
    );
    tree.write(
        "ui/app/src/runs/list.ts",
        "import { text } from \"../graphs/text.ts\";\nimport { page } from '../shell/page.tsx';\n",
    );
    tree.write(
        "ui/app/src/graphs/text.ts",
        "import { list } from \"../runs/list.ts\";\nconst later = import('../runs/list.ts');\n",
    );
    tree.write("ui/app/src/shell/page.tsx", "import \"../runs/list.ts\";\nimport { a } from \"../../../../typescript/kinegraph/src/a.ts\";\n");
    tree.write(
        "typescript/kinegraph/src/stuff/a.ts",
        "import { b } from \"kinegraph/describe\";\n",
    );
    tree.write(
        "typescript/kinegraph/src/planted/x/b.ts",
        "import \"../../../../c.ts\";\n",
    );
    tree.write(
        "docs/spec/contexts.md",
        "# Contexts\n```\nruns\n```\n## 2. The map\n```\nintake | rehearsals\nreleases\nruns\ngraphs\naccess\n```\n",
    );
    tree.run("git init --quiet");

    let said = tree.xtask("map :!*/src/planted/*");

    let refused = [
        "crates/cli/settings/Cargo.toml: it imports `text`, and `cli` imports `cli`, `formats`, `utils` alone, and no line of `imports-also` names `cli/settings` with `graphs`",
        "crates/cli/asks/Cargo.toml: it imports `rule`, and `cli` imports `cli`, `formats`, `utils` alone, and no line of `imports-also` names `cli/asks` with `runs`",
        &format!(
            "{}: `imports-also` names `cli/gone`, which is the folder of no crate of the workspace; write a crate's folder under `crates/`, or remove the line",
            line("cli/gone")
        ),
        &format!(
            "{}: `imports-also` names `runs` for `cli/leaf`, which imports no crate of `runs`; remove the line",
            line("cli/leaf")
        ),
        &format!(
            "{}: `imports-also` names `nowhere` for `cli/leaf`, and it is no context of the map; name a context of `contexts`, or remove the line",
            line("cli/leaf")
        ),
        &format!(
            "{}: `imports-also` names `releases` for `cli/settings`, which imports no crate of `releases`; remove the name",
            line("cli/settings")
        ),
        &format!(
            "{}: `imports-also` names `crates/cli/leaf`, which is the folder of no crate of the workspace; write a crate's folder under `crates/`, or remove the line",
            line("crates/cli/leaf")
        ),
        &format!(
            "{}: `imports-also` names no context for `cli/bare`; remove the line",
            line("cli\\u002Fbare")
        ),
        &format!(
            "{}: `imports-also` names `graphs` for `cli/asks`, which imports no crate of `graphs`; remove the line",
            line("cli/asks")
        ),
        "crates/cli/settings/Cargo.toml: it imports `keys`, and only `hosts` imports `infrastructure`",
        &format!(
            "{}: `imports-also` names `packs/reads`, and only a crate of `cli` takes a line of it; remove the line",
            line("packs/reads")
        ),
        "crates/packs/reads/Cargo.toml: it imports `rule`, and `packs` imports `sdk`, `formats` alone",
        &format!(
            "{}: `imports-also` names `sdk/kind`, and only a crate of `cli` takes a line of it; remove the line",
            line("sdk/kind")
        ),
        &format!(
            "{}: `imports-also` names `utils/low`, and only a crate of `cli` takes a line of it; remove the line",
            line("utils/low")
        ),
        "crates/odd/one: the crate stands at no place of the map, which is `crates/<row>/<crate>`, or `crates/contexts/<context>/<layer>/<crate>`",
        "crates/utils/up/Cargo.toml: it imports `top`, and the row `hosts` is above `utils`",
        "crates/mechanisms/each/Cargo.toml: it imports `words`, and `mechanisms` imports `utils` alone",
        "crates/sdk/kind/Cargo.toml: it imports `each`, and `sdk` imports `sdk`, `formats`, `utils` alone",
        "crates/contexts/runs/api/serve/Cargo.toml: it imports `store`, and only `hosts` imports `infrastructure`",
        "crates/contexts/runs/domain/core/Cargo.toml: it imports `serve`, and the layer `api` is above `domain`",
        "crates/contexts/graphs/domain/text/Cargo.toml: it imports `core`, and the context `runs` is not below `graphs`",
        "crates/contexts/intake/api/take/Cargo.toml: it imports `trial`, and `intake` and `rehearsals` are strangers",
        "python/kinegraph/src/kinegraph/formats/misc: the folder names no context of the map",
        "python/pyproject.toml: import-linter's layers stand as intake | rehearsals, releases, runs, graphs, access, and the map's as intake | rehearsals, runs, releases, graphs, access",
        "typescript/kinegraph/src/stuff: the folder names no context of the map",
        "ui/app/src/graphs/text.ts:1: `../runs/list.ts`: the context `runs` is not below `graphs`",
        "ui/app/src/graphs/text.ts:2: `../runs/list.ts`: the context `runs` is not below `graphs`",
        "ui/app/src/runs/list.ts:2: `../shell/page.tsx`: `shell` stands above every context",
        "crates/packs/first/Cargo.toml: it imports `two`, and `packs` imports `sdk`, `formats` alone",
        "crates/utils/built/Cargo.toml: it imports `top`, and the row `hosts` is above `utils`",
        "ui/app/src/shell/page.tsx:2: `../../../../typescript/kinegraph/src/a.ts`: the path leaves the package `ui/app`",
        "docs/spec/contexts.md:7: the page's map stands as intake | rehearsals, releases, runs, graphs, access, and the map's is intake | rehearsals, runs, releases, graphs, access; write the map's lines in a fenced block under `## 2. The map`, one line from the top for each, strangers on one line split by `|`",
    ];
    let mut printed: Vec<&str> = said.out.lines().collect();
    let mut owed: Vec<String> = refused
        .iter()
        .map(|fault| format!("[ERROR] {fault}"))
        .collect();
    printed.sort_unstable();
    owed.sort_unstable();
    assert_eq!(
        (said.exit, printed),
        (Some(1), owed.iter().map(String::as_str).collect()),
        "{}",
        said.err
    );
    tree.write(
        "python/pyproject.toml",
        &pyproject("\"(runs)\", \"(releases)\""),
    );
    let said = tree.xtask("map :!*/src/planted/*");
    assert!(!said.out.contains("python/pyproject.toml"), "{}", said.out);
    let list = "containers = [\"kinegraph.formats\"]";
    let swapped = pyproject("\"(releases)\", \"(runs)\"");
    tree.write(
        "python/pyproject.toml",
        &swapped.replace(list, "containers = \"kinegraph.formats\""),
    );
    let said = tree.xtask("map :!*/src/planted/*");
    let judged = "[ERROR] python/pyproject.toml: import-linter's layers stand as intake | rehearsals, releases, runs, graphs, access, and the map's as intake | rehearsals, runs, releases, graphs, access";
    assert!(said.out.lines().any(|line| line == judged), "{}", said.out);
    tree.write(
        "python/pyproject.toml",
        &swapped.replace(list, "containers = [\"kinegraph.models\"]"),
    );
    let said = tree.xtask("map :!*/src/planted/*");
    let missing = "[ERROR] python/pyproject.toml: no contract of `[tool.importlinter]` names `kinegraph.formats` in its `containers`, and the map's order is intake | rehearsals, runs, releases, graphs, access";
    assert!(said.out.lines().any(|line| line == missing), "{}", said.out);
    tree.write(
        "docs/spec/contexts.md",
        "# Contexts\n## 2. The map\nNo block.\n",
    );
    let said = tree.xtask("map :!*/src/planted/*");
    let none = "[ERROR] docs/spec/contexts.md:1: there is no block under `## 2. The map`, and the map's is intake | rehearsals, runs, releases, graphs, access; write the map's lines in a fenced block under `## 2. The map`, one line from the top for each, strangers on one line split by `|`";
    assert!(said.out.lines().any(|line| line == none), "{}", said.out);
    tree.run("rm docs/spec/contexts.md");
    let said = tree.xtask("map :!*/src/planted/*");
    assert!(said.out.lines().any(|line| line == none), "{}", said.out);
    tree.run("rm crates/map.toml");
    let said = tree.xtask("map");
    assert_eq!((said.exit, said.out.as_str()), (Some(2), ""));
    assert_eq!(
        said.err,
        "xtask map: `crates/map.toml` cannot be read: No such file or directory (os error 2). — fix: Run it from the repository's root.\n"
    );
    tree.write("crates/map.toml", "contexts = \"alpha\"\n");
    let said = tree.xtask("map");
    assert_eq!((said.exit, said.out.as_str()), (Some(2), ""));
    assert!(
        said.err
            .starts_with("xtask map: `crates/map.toml` is not the map's form: ")
            && said
                .err
                .ends_with(" — fix: Write `crates/map.toml` as its header says.\n"),
        "{}",
        said.err
    );
}
