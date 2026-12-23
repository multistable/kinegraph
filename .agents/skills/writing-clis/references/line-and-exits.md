# The line and its exits

What a leaf prints, and how the program exits. The line's fields are command line §2, its version §3, the exit classes §4. This says what an author does with them.

1. **A leaf returns a result or a refusal, and never writes.** One place makes the line from what the leaf returned, writes it with its one line feed, and exits with its class. So a leaf cannot print twice, print nothing, or exit with a status that its line does not say. Held by a reader. The page's law is F1.
2. **`ok` is `true` only where the leaf did what it was asked and, where it judges, found it right.** A leaf that judges (`check`, `test`, `releases plan`, `doctor`) answers a no as a refusal, with what it found in `details` (§2). A result that says "nothing happened" under `ok: true` is a fault. Held by a reader.
3. **`args` is what the leaf ran with,** by name, as the reader of words gave it, and never the shell's text again. Held by a reader.
4. **The code sets the exit.** Choose the code by what the caller can do: `usage` for the words, `not_found` for what is not there, `refused` for what may not be done as things stand, `unauthenticated` for the credential, `invalid_input` for a file or a value, `transient` for what may succeed later, `generic` for a fault, a scenario that does not pass, or a check of `doctor` that fails (§4). A new reason takes one of the seven, and no new code is made. Held by a reader.
5. **A reader that closes standard output does not change the exit.** The program exits as the line that it could not write would have (§4). A leaf never treats the closed pipe as its own failure. Held by a reader.
6. **A field that is not there is left out,** never written as null, and a reader ignores a field that it does not know (§3). Adding a field never raises `format_version`; removing or renaming one does. Held by a reader.
7. **A line says which server was asked.** Where a leaf asked a server, or tried to, its line holds `server`, and `space` where it asked about a space, each with the source that gave it (§2, §6). The one place that writes the line writes them, and a leaf adds nothing. Held by a reader.
