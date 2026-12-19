# Where this tool comes from

Parts of it are from the tool of the same name of [munus](https://github.com/multistable/munus) at `5ab447bd31afb14566779abdb615758c324d802e`, by The munus Authors, under the same licence. They are copied and cut down, not shared, and each file that holds one says so at its head.

| Here | There | What differs |
|---|---|---|
| `.cargo/config.toml` | The same | Nothing |
| `src/finding.rs` | `src/finding.rs`, `src/report/render.rs` | A rule's name is a word, and no list holds them. A failed tool has a form for GitHub |
| `src/tool.rs` | `src/stage/tool.rs` | The commands are in `members.toml`. The exit alone says whether a tool is content |
| `src/reports/cargo.rs` | `src/stage/cargo_messages.rs`, `src/stage/cargo_lints.rs` | Errors alone are read. A lint of cargo's that names itself on its first error alone is `cargo` on the next |
| `src/land.rs` | `src/args/land.rs` and its modules, at `671a23c3ec720c92c389a290ec361e584e57cd76` | The order of the checks and the merge at the exact head alone. GitHub's rule holds `ci-ok` and threads; a branch that is behind `main` is refused by a check of this repository's own; no message file, no signers and no walk. Who may open a change: a code owner who is no bot, or Dependabot, the app (`whose.rs`), with no other exemption |
