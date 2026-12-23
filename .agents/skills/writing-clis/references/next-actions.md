# Next actions

A next action is what a caller runs after a line, as it is written. Its form is command line §2, and what it may hold is §6 and §10.

1. **After a result that names something further, the list holds the invocation that reads it:** a run that was started, a deployment that was made, a file that was written (§2). Held by a reader. The census's check is *next actions after success*.
2. **A refusal's list holds at least `kinegraph describe <path>`** of the leaf that refused, or `kinegraph describe` where no leaf answered (§2). Held by a reader.
3. **A next action holds no placeholder,** and nothing that the caller wrote. What it names is what the program or a server found: a run's id, a leaf's path, a file as the system resolves it, the server and the space. Where it would need a value that only the caller has, such as a payload, it is left out (§10). Held by a reader.
4. **A found value is one shell word,** in single quotes wherever `sh`, `bash` or `zsh` would read it as more than one (§2). Held by a reader. The census's check is *next actions run*.
5. **Each names only options that its leaf takes,** and the server and the space where its leaf asks one (§6). Held by a reader. The census's check is *next actions run*.
6. **The most useful comes first,** and each has a one-sentence `description` of what it does. Held by a reader.
7. **No next action confirms for the caller:** none holds `--yes` (§7). Held by a reader. The census's check is *confirming is deliberate*.
