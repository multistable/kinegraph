# Leaves that stay

A leaf that stays goes on until it is told to end or what it follows ends. What it writes is command line §1, item 5, and its exit §4. *Stream* is the API's word, for a reply that stays open (API §6): a leaf that stays writes *events*. A leaf neither builds a client nor prints: the program prints the line, takes the events of a leaf that stays, and writes the file of `--out`.

1. **A leaf that stays writes events,** each a JSON object on a line of its own, with `event`, a name that its description lists in `events`, and that event's own members (§1, §7). Held by a reader.
2. **The first event is `ready`,** with what a caller needs to go on, which the leaf's description states: `serve`'s holds `url`. It alone holds `format_version` and `command`, with `server` and `space` where the leaf asked a server. A leaf that cannot begin writes a refusal, which is a line, and nothing else. Held by a reader.
3. **A `heartbeat` follows each stretch of the length that §1 states in which nothing else was written,** so that a reader tells a quiet leaf from a broken one. Held by a reader.
4. **The last event is `end`,** with `ok`, and with `error` and `fix` where the leaf ended badly. A failure after `ready` is written as `end`, and never as an event of another form. Held by a reader.
5. **The exit is the authority:** `0` where the leaf was told to end or what it follows ended, and otherwise the class of what ended it. A leaf that stays states no time limit (§7). Held by a reader.
6. **Each event is bounded as a result's line is.** One that would be longer is cut, with its count, and names the leaf that reads it whole. Held by a reader. The census holds it as *budgets*.
7. **A leaf that follows a server's stream asks again,** with the number that it holds, where the stream closes without its end or goes silent for as long as API §6 says, and ends as `server_unreachable` only where asking again fails (§1). Held by a reader.
8. **A leaf stays only where it must.** A leaf that gives one answer, however long it waits for it, answers with one line. Held by a reader.
