# Describing a leaf

What `describe` returns is command line §7, and the tree is §8. A leaf's entry in the tree is its description: `describe` gives it, and `<path> --help` is the same answer, so it is written once.

1. **The description is one sentence, an order,** that tells the leaf apart from every other: two leaves whose `description` differs only in their paths are one leaf too many, or two that say too little. Held by a reader. The census holds it as *told apart*.
2. **The template shows each argument as `<name>`,** and each part that may be left out in square brackets. Held by a reader.
3. **Examples are taken as they are written,** as many as §7 allows, each a literal invocation that the tree takes. The first is the one that a usage refusal leads with, so it is the commonest use. No example of a `destructive` leaf holds `--yes`: it is answered as `unconfirmed`, which says what the leaf would do (§7). Held by a reader. The page's law is F3. The census holds it as *confirming is deliberate*.
4. **The effect is that of the plain form:** `read`, `write` or `destructive`. An option that makes it stronger declares its own effect, and the description says so. A `destructive` leaf does nothing without `--yes`. Held by a reader. The census holds it as *effects are declared*.
5. **`permissions` lists each permission that the leaf's calls need,** by the names of principals §3, and is empty for a leaf that asks no server. Held by a reader. The census holds it as *permissions*.
6. **`timeout_seconds` is how long the leaf may take in all,** across every call that it makes; a leaf that stays states none. Past it, the leaf is refused as `leaf_timed_out`. Held by a reader.
7. **The leaf's reasons are each that an invocation of it can meet,** among them the reasons of its calls, and no other. Held by a reader. The page's law is F3.
8. **`result` names the schema of what the leaf gives,** and `describe <path> --result` prints the schema. A part of a result, and the file that `--out` writes, pass it too. Held by a reader. The page's law is F3.
9. **A leaf that stays lists its events,** each by its name, in `events` (§1). Held by a reader.
10. **A leaf that composes says what it composes** in its description: which calls it asks, in what order, and what it gives. Held by a reader.
