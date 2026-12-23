# Streams

A leaf that stays goes on until it is told to end or what it follows ends. Its stream is command line §1, item 5, and its exit §4.

1. **A leaf that stays writes one JSON object per line,** each with `event`, a name that its description lists in `events`, and that event's own members. Held by a reader.
2. **The first line is `ready`,** with what a caller needs to go on, such as an address, and it alone holds `format_version` and `command`. A leaf that cannot begin writes a refusal as its only line. Held by a reader.
3. **A `heartbeat` follows each 15 seconds in which nothing else was written,** so that a reader tells a quiet stream from a broken one. Held by a reader.
4. **The last line is `end`,** with `ok`, and with `error` and `fix` where the leaf ended badly. A failure after the first line is written as the `end` line, and never as a line of another form. Held by a reader.
5. **The exit is the authority:** `0` where the leaf was told to end or what it follows ended, and otherwise the class of what ended it. Held by a reader.
6. **Each line is bounded as a result's line is.** An event that would be longer is cut, with its count, and names the leaf that reads it whole. Held by a reader. The census's check is *budgets*.
7. **Use a stream only where the leaf stays.** A leaf that gives one answer, however long it waits for it, answers with one line. Held by a reader.
