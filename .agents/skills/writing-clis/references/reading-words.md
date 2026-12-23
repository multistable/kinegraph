# Reading words

How an invocation's words become a leaf and its arguments is command line §5, and the rule for a leaf's words is §8. This says how an author chooses them.

1. **Take the call's members by their own names.** A leaf that makes one call has a positional argument for what it works on, as its template says, and an option for each other member, of the member's name with a hyphen for each underscore: `started_from` is `--started-from` (§8). Nothing is renamed between the API page and the terminal. Held by a reader. The census's check is *parity*.
2. **Give a value in the form that §8's table gives for its member.** A text, a number or a word of a closed set is given as it is; a list is the option once for each item; an object is JSON text, `@<path>` to read it from a file, or `@-` to read it from standard input. A revision is one word, `<workflow>@<digest>`. Held by a reader.
3. **Add no option that the call lacks.** The only options beyond the call's members are those that §8 names: `--server`, `--space`, `--out`, `--human`, `--help` and `--yes`. A convenience, such as "the last day", is not added: the option takes the value, and the leaf's first example shows one. Held by a reader. The census's check is *parity*.
4. **An option whose schema is a boolean is a switch,** and every other takes a value (§5). Name an option so that a reader can tell which: a switch says what it turns on. Held by a reader.
5. **A leaf never asks a person for a word.** It reads its words, its variables and the files that they name, and waits for no key; where standard input is closed and no terminal is there, it does not wait. Held by a reader. The census's check is *closed input*.
6. **A credential is never a word of an invocation.** A leaf that needs one has it from the variable or the file of §6. Held by a reader. The page's law is F4.
