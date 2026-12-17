# Where this tool comes from

Parts of it are from the tool of the same name of [munus](https://github.com/multistable/munus) at `5ab447bd31afb14566779abdb615758c324d802e`, by The munus Authors, under the same licence. They are copied and cut down, not shared, and each file that holds one says so at its head.

| Here | There | What differs |
|---|---|---|
| `.cargo/config.toml` | The same | Nothing |
| `src/finding.rs` | `src/finding.rs`, `src/report/render.rs` | A rule's name is a word, and no list holds them. A failed tool has a form for GitHub |
| `src/tool.rs` | `src/stage/tool.rs` | The commands are in `members.toml`. The exit alone says whether a tool is content |
| `src/reports/cargo.rs` | `src/stage/cargo_messages.rs`, `src/stage/cargo_lints.rs` | Errors alone are read. A lint of cargo's that names itself on its first error alone is `cargo` on the next |
