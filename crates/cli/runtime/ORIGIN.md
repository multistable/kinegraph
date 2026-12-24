# Where this crate comes from

Parts of it are from the crate `munus-cli` of [munus](https://github.com/multistable/munus) at `5788f814411d9ab7c18b1f502f3bcaed481468a1`, by The munus Authors, under the same licence. They are written again to the [command line page](../../../docs/spec/cli.md), not shared: where the two differ, the page wins, and the table says each difference first.

| Here | There | What differs |
|---|---|---|
| `src/words.rs` | `src/line/mod.rs`, `src/line/options.rs` | Before a leaf's path only four switches stand, and an option there is no leaf's, so its value is a positional word: munus reads a flag anywhere as its leaf's. A word that opens with `--` is an option, and there is no `--`. An option's value is never a word that opens with `--`: that word is read next as an option, where munus drops it. A switch given twice is taken. The words are judged in their order, positional words among them, and `invalid_argument` waits until `--help` is answered. A value is passed on as it is written. No bound on the words' count or length |
| `src/misread.rs` | `src/line/refused.rs` | The refusals are the page's reasons, in its order, with its details; a switch given a value is `invalid_argument` wherever it stands. A refusal's next actions open with the nearest path or first word, or the leaf's first example, and end with `kinegraph describe` |
| `src/nearest.rs` | `src/nearest.rs` | The edit distance over code points, with no swap and no canonical form, measured word for word against the tree's paths and first words; one leads, not three near ones. An option's nearest are three, however far |
| `src/tree.rs` | `src/command/mod.rs`, `Tree` | A leaf is its description alone: how it runs is not the tree's |
| `src/parameters.rs` | `src/line/options.rs` | An option is read from the leaf's `parameters` and its positional arguments from its `template` |
