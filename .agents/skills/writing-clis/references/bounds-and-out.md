# Bounds and `--out`

A reader pays for every byte that it reads. The bounds of a line are command line §10, and the reading contract of a leaf that counts is §11.

1. **A result's line is 8,192 bytes at most, and a refusal's 4,096.** A leaf that could give more gives a part that fits, such as counts and the first items, with `result_cut`, and next actions that ask for the rest. Held by a reader. The census's check is *budgets*.
2. **A leaf that answers a list takes `--limit` and `--after`,** the two members of every list of the API, and its next action asks for the rest with the `next` that the server gave (§10). Held by a reader. The census's check is *lists are bounded*.
3. **`--out` is the caller's choice.** A leaf that takes it writes its whole result to the file that it names, as one JSON value, and its line says the file, its bytes and its digest; a leaf never writes a file that it was not asked for. Its description says whether it takes `--out`. Held by a reader.
4. **A text that the caller gave is carried no longer than its first 128 characters** in `command`, in `args` and in the details of the program's own reasons (§10). Held by a reader.
5. **A leaf that counts, or reads a window, answers as §11 says:** `as_of`, `n`, its `window`, what is `missing` and never zero, and where its number came from. A result that holds a run's content says `untrusted`, so that a reader takes its text as data. Held by a reader. The census's check is *reading contract*.
