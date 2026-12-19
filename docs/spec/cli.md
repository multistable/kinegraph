# The command line

What the program `kinegraph` prints each time it is invoked, and what a program that reads it may rely on: the one line and its fields, the exit classes, the reasons, how a refusal of a server's becomes a refusal of the program's, how a leaf finds its server and its credential, what `describe` returns, and what is not promised. This page states version 1 of the line. It builds on the [API](api.md), whose problems the line carries, and on [principals](principals.md), which say what a credential is. Its reader is an agent or a script that runs `kinegraph`, and whoever writes a leaf.

*The command line* is the program `kinegraph`, as every page says it. Two words that a reader might expect here are another page's: a *command* is what the machine asks of a runner (machine §3), and a run has an *output* (document §6). So this page says *leaf* of one thing that the program does, *invocation* of one running of the program with the words that it is given, and *line* of what it prints.

## 1. The one line

1. **Every invocation is answered with exactly one JSON object, the *line*,** on standard output, ended by one line feed. The program does not ask what its standard output is attached to: it prints the same line to a terminal as to a pipe. It asks nothing of whoever runs it, and waits for no key.
2. **An invocation that is not answered with what was asked is answered with a line too: a *refusal*.** An unknown leaf, an unknown option, a variable that is not understood, a server that does not start and a server's problem (§5) are each a refusal, and never text of another form.
3. The line is written in UTF-8, with no space between tokens, and its fields in the order of §2. A reader reads each field by its name.
4. Nothing else is written to standard output. Standard error holds what a person may watch: a note of progress, and the log of a leaf that stays ([security](security.md) §4). A program never reads standard error for a value.
5. **A leaf that stays,** which is one that serves until it is told to end, prints its line when it is ready, and nothing more on standard output. It ends with the exit class `0` where it was told to end, and otherwise with the class of what ended it, said on standard error. One that cannot begin prints a refusal as its line.

A result:

```json
{"format_version":1,"ok":true,"command":"kinegraph","args":{},"result":{"version":"0.1.0"},"next_actions":[{"command":"kinegraph describe","description":"Describe the program: its version, and every leaf of its tree."}]}
```

A refusal:

```json
{"format_version":1,"ok":false,"command":"kinegraph chek","error":{"code":"usage","reason":"unknown_leaf","message":"The invocation names no leaf of the tree.","details":{"words":"chek"}},"fix":"Name a leaf of the tree: the next actions describe the nearest leaf and list every leaf.","next_actions":[{"command":"kinegraph describe check","description":"Describe `check`, the leaf nearest to what was asked."},{"command":"kinegraph describe","description":"Describe the program: its version, and every leaf of its tree."}]}
```

## 2. The fields

| Field | Type | Present | Meaning |
|---|---|---|---|
| `format_version` | whole number | always | the line's version: `1` (§3) |
| `ok` | boolean | always | `true` where the leaf did what it was asked and, where it judges something, found it right. `false` where the line is a refusal |
| `command` | text | always | the program's name and the path of the leaf that answered, such as `kinegraph describe`. Where no leaf answered, the program's name and the words that were read as a path |
| `args` | object | where `ok` is `true`; in a refusal, where a leaf read its arguments | what the leaf ran with, by name, and `{}` where it was given nothing |
| `result` | any JSON value | where `ok` is `true` | what the leaf gives, of the form that its description states (§7) |
| `error` | object | where `ok` is `false` | the refusal: `code`, `reason`, `message` and `details`, below |
| `fix` | text | where `ok` is `false` | what to do next, as an instruction. It is the same each time for a reason |
| `next_actions` | list | always | invocations that may follow, the most useful first. The list may be empty |

The parts of `error`:

| Field | Type | Meaning |
|---|---|---|
| `code` | text | the refusal's class, one of the seven of §4. It sets the exit class. A program branches on it |
| `reason` | text | the fixed name of why, in lower case with underscores (§5). A program branches on it |
| `message` | text | the reason's sentence, which is the same each time. A program never reads it for a value |
| `details` | object | what this refusal says beyond its reason, under the keys that the reason states |
| `details_cut` | boolean | present, and `true`, where a server's details were cut to the bound of a line (§10) |

Each of `next_actions` is a *next action*, an object with `command`, an invocation that runs as it is written, and `description`, what it does, in one sentence. A next action holds no placeholder. It is made from the tree and from what the program or a server found, and never from a word as the caller wrote it (§10).

A line whose `ok` is `true` holds `result`, and neither `error` nor `fix`. A line whose `ok` is `false` holds `error` and `fix`, and no `result`.

**A leaf that judges says `false` for a no.** `check` judges a document, and `test` judges its scenarios (§8). Where what such a leaf judged did not pass, its line is a refusal, with what was found in `details`. So one field says whether a caller goes on, and a document that the check refuses is a refusal from the leaf that checks it as it is from the one that deploys it.

## 3. The line's version, and a reader's two duties

1. Every line holds `format_version`, a whole number in its plain spelling, with no sign, fraction or exponent. It is `1`.
2. **A reader ignores a field that it does not know.** A release may add a field to the line, to `error`, to a next action, to a result or to a description, and adding one never raises the number.
3. **A reader refuses a line whose `format_version` it does not know,** and reads no other field of it. The number is raised only for a change that a reader of the older one would misread: a field removed or renamed, a field given another type, or a value taken from a set that this page calls closed.
4. The reasons may grow. A reader that meets a reason that it does not know still has the `code`, the `fix` and the exit class. The seven codes and the eight exit classes are closed.

What a release may and may not change of a format, the [versions](versions.md) page says for every one of them (§2).

## 4. The exit classes

The exit status of the process gives the *exit class* of the line, so that a script branches without reading it.

| Exit | Code | Meaning |
|---|---|---|
| `0` | none: `ok` is `true` | the leaf did what it was asked |
| `1` | `generic` | a failure that no other class describes: a fault of the program's or of a server's own, and a scenario that does not pass |
| `2` | `usage` | the invocation, or a variable or a setting that the leaf reads, is not in a form that the leaf takes |
| `3` | `not_found` | what the leaf was asked about is not there |
| `4` | `refused` | what was asked may not be done as things stand |
| `5` | `unauthenticated` | the server wants a credential, or a good one |
| `6` | `invalid_input` | a file or a value that the leaf was given is not what the leaf takes: a document that the check refuses is one |
| `7` | `transient` | the leaf could not finish, and the same invocation may succeed later |

A refusal exits with the class of its `code`, and a result with `0`. The six classes of the API's reasons (API §4) are six of these codes by the same names, and `usage` is the command line's own.

The program also exits `1`, with one note on standard error, where the system refuses the write of its line, as it does to a pipe whose reader has gone.

## 5. The reasons

**A server's problem is carried whole.** Where a leaf asks a server and is answered with a problem (API §4), the line is a refusal whose `code` is the problem's `code`, whose `reason` is its `reason`, whose `message` is its `title`, whose `details` are its `details`, and whose `fix` is its `fix`. So what an agent learns of a reason from the API holds of the command line, and `GET /v1/reasons` lists them (API §4).

**The program's own reasons** are those that no server gives as a problem's:

| Reason | Code | Given where | Keys of `details` |
|---|---|---|---|
| `invalid_word` | `usage` | a word of the invocation is not text: its bytes are not UTF-8 | `index`, the word's number, counted from 1 after the program's name |
| `unknown_leaf` | `usage` | the first words of the invocation spell no path of the tree | `words` |
| `unknown_option` | `usage` | a word that opens with `--` is no option that the leaf takes | `option` |
| `invalid_variable` | `usage` | a variable that the program reads (§6, §9) holds a value that is not understood, or two that may not be given together are | `variable`, `expected` |
| `invalid_argument` | `usage` | an argument that the leaf needs is missing, or one is not of the form that the leaf's description states | `argument`, `expected` |
| `unconfirmed` | `usage` | a leaf whose effect is `destructive` (§7) was not given `--yes` | `would`, what it would do |
| `no_space` | `usage` | a leaf that asks a server about a space was given none (§6) | |
| `credential_unusable` | `usage` | the file that is to hold the credential cannot be read, or what it or the variable holds is no credential: it is empty, longer than 8 KiB, or holds white space inside or a control character | `source`, which is `variable` or `file`, and `why`. Neither holds the credential |
| `settings_refused` | `usage` | a leaf that reads a server's settings is given settings that do not pass ([settings](settings.md) §4) | `count`, how many settings do not pass, and `settings`, as many as fit (§10), each with the setting's name and why it does not pass |
| `store_refused` | `refused` | a server does not start on its store: another server has sole use of it, or the other runner has served it ([local runner](local.md) §1), or it is at a version that the build does not serve (versions §3) | `why`, which is `in_use`, `other_runner` or `version`; and with `version`, `store_version` and `server_version` |
| `server_unreachable` | `transient` | the server did not answer: no connection, or no answer in time | `server`, and `why` |
| `server_unverified` | `refused` | the server's certificate is not verified (§6) | `server` |
| `answer_unread` | `generic` | the server's answer is neither what the call answers nor a problem, as where something in front of the server answered for it | `status` |
| `document_refused` | `invalid_input` | the check refuses a document ([document](document.md) §7). A deployment's refusal says the same of a document by the same name ([deployments](deployments.md) §8) | `count`, how many findings there are, and `findings`, as many as fit (§10), in the check's order ([types](types.md) §3) |
| `not_passed` | `generic` | a scenario does not pass ([scenario](scenario.md) §6) | `passed` and `not_passed`, two counts, and `scenarios`, as many of those that did not pass as fit, each with its name, how its rehearsal stopped, and its differences |
| `write_refused` | `refused` | the system refuses a write that the leaf was asked to make, such as that of `--out` (§10) | `path`, as the system resolves it, and `why` |

A leaf may have reasons of its own beside these. Its description lists every reason that an invocation of it can meet (§7), and the page that states the leaf states them.

**How an invocation's words are read.** A word that opens with `--` is an *option*, and every other word is positional. Every leaf takes `--human` and `--help`, anywhere among the words. The longest path of the tree that the first positional words spell names the leaf, and the words after it are the leaf's own. With no positional word the leaf is `describe`. `--version`, with no leaf named, gives the program's version and runs no leaf. An invocation is refused for the first of these that holds: `invalid_word`, `unknown_leaf`, `unknown_option`, `invalid_variable`, and then the leaf's own, with `invalid_argument` first among them.

## 6. A leaf that asks a server

Some leaves work where they are, on files, and ask no server: `check` is one. The others make calls of the [API](api.md), and are told three things:

| What | Option | Variable | Where neither says |
|---|---|---|---|
| the server's address: `http://` or `https://`, a host, and a port where it is not the scheme's own | `--server` | `KINEGRAPH_SERVER` | `http://127.0.0.1:5463`, where a server in development listens ([settings](settings.md) §2) |
| the space (principals §1) | `--space` | `KINEGRAPH_SPACE` | none, and a leaf that needs one is refused as `no_space` |
| the credential (principals §2) | none: a secret is never an argument | `KINEGRAPH_CREDENTIAL`, which holds it, or `KINEGRAPH_CREDENTIAL_FILE`, which names the file that holds it | none is presented, which a server in development takes as the development identity (principals §2.4) |

An option wins over its variable. The two variables of the credential are not given together. The credential is read each time a leaf runs, with the white space around it left out, and it is sent in the `Authorization` header as the principals page says (§2). The program sends no `Origin` header, so the origin rule passes it (API §3).

Where the address is `https://`, the program verifies the server's certificate and its name against the system's own certificates, and asks nothing of a server that does not pass (`server_unverified`).

**A leaf that makes one call gives the call's answer as its `result`,** member for member and within the bounds of a line (§10), and a problem as its refusal (§5). A leaf that makes several says in its description what it gives.

**A request that the program makes again is the same request.** Where a call takes a key or an id of the caller's (API §8), the leaf takes it as an argument, and the program makes none up. So an invocation that is made again asks for the same thing.

## 7. What `describe` returns

`kinegraph describe` returns the *description* of the program: one object under `program`. `kinegraph describe <path>` returns the leaf whose path is `<path>`, under `leaf`. The words of a path may be given apart.

The program, under `program`:

| Field | Meaning |
|---|---|
| `name`, `version` | the program's name, and its version (versions §4) |
| `contexts` | the contexts that the program is designed in ([contexts](contexts.md)) |
| `editions` | the editions that the build carries (versions §2) |
| `store` | the store's version that the build is at (versions §3) |
| `leaves` | every leaf of the tree, each with its `path` and its `description`, in the order of the tree |
| `options` | the options that every leaf takes, each with its `name` and its `description` |

A leaf, under `leaf`:

| Field | Meaning |
|---|---|
| `path` | the leaf's path in the tree: lower-case words of letters, digits and hyphens, one space apart |
| `description` | what the leaf does, as an order, in one sentence |
| `template` | the form of an invocation of the leaf, with each argument written `<name>` and each part that may be left out in square brackets |
| `parameters` | the JSON Schema of the leaf's `args` |
| `result` | the JSON Schema of the leaf's `result` |
| `examples` | invocations that run as they are written |
| `effect` | what the leaf does to what it works on: `read`, `write` or `destructive`. The set is closed |
| `server` | whether the leaf asks a server (§6) |
| `stays` | whether the leaf stays (§1) |
| `errors` | the reasons that an invocation of this leaf can meet, each with its `reason`, its `code`, its exit class and its `fix`. Of a leaf that asks a server, the reasons of its calls are among them |

1. `<path> --help` returns what `kinegraph describe <path>` returns, and the leaf that the invocation named does not run. `kinegraph --help` and the bare program return what `kinegraph describe` returns.
2. **A leaf whose effect is `destructive` does nothing without `--yes`.** Without it the leaf is refused as `unconfirmed`, and the refusal says what the leaf would do. Nothing asks a person to type an answer.
3. After the program's description, the next actions describe leaves. After a leaf's, the next action describes the program.

## 8. The tree

The *tree* is the leaves of a build, in their order. It grows with what the program does, and `describe` gives the whole tree of the build at hand. These leaves are stated so far, each beside the page that states what it works on:

| Leaf | What it does | What it works on |
|---|---|---|
| `describe` | says what the program is, or what one leaf is | this page (§7) |
| `check` | checks a document where it is, and asks no server | [document](document.md) §7 |
| `test` | rehearses the scenarios of a document where they are, and asks no server | [scenario](scenario.md) |
| `config check`, `config show` | check a server's settings, and show them | [settings](settings.md) §1 |
| `migrate` | moves a store forward | [versions](versions.md) §3 |

## 9. The rendering for a person

1. A person asks for a *rendering* instead of the line with the option `--human`, or with the variable `KINEGRAPH_OUTPUT` set to `human`. `KINEGRAPH_OUTPUT=json`, an empty value and no value all ask for the line. The option wins over the variable, and any other value of the variable is refused as `invalid_variable`.
2. The rendering is made from the line alone, and shows nothing that the line lacks. A result is rendered on standard output and a refusal on standard error, and the exit class is the line's.
3. The rendering sends a terminal no control character: each is written as its escape, as in the line (§10).
4. **The rendering is not promised.** Its layout and its wording may change in any release. A program reads the line.

## 10. The bounds of a line

1. The line holds exactly one line feed, its last byte.
2. Inside a text, `"`, `\` and the characters U+0000 to U+001F are escaped as JSON asks. So are those that could end a line for some reader or steer a terminal, each as `\u` and four lower-case hexadecimal digits: U+007F to U+009F, U+2028, U+2029, and the bidirectional controls U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069.
3. A text that the caller gave is carried no longer than its first 128 characters, and one that was cut is followed by `…`. This holds in `command`, in `args` and in the details of the program's own reasons.
4. **A refusal's line is 4,096 bytes at most, and a result's line 8,192.** A list in a refusal's `details` holds as many items as fit, and a count beside it says how many there are. Where a server's problem would pass the bound, its `details` are given in part, and `details_cut` says so (§2).
5. **A result that would be longer is given in part, or in a file.** A leaf whose answer may pass the bound gives a part that fits, such as counts and the first items, and its next actions ask for the rest. Where the invocation gives `--out` and a path, the leaf writes its whole result to that file as one JSON value, and its line's `result` holds `out`, the path as the system resolves it, with `bytes` and `sha256`. A leaf's description says whether it takes `--out`.
6. No next action holds a word as the caller wrote it. What it names is what the program or a server found: a run's id, a leaf's path, a file as the system resolves it. Where a next action would need a value that only the caller has, such as a payload, it is left out.
7. A line nests no deeper than anything that is read ([bounds](bounds.md) §1).

## 11. What is not promised

- The rendering for a person (§9).
- The wording of any `message`, `fix` or `description`. A program branches on `code`, on `reason` and on the keys of `details`.
- The order of the fields in the line, and of the keys in any object.
- That an object holds only the fields that this page lists: fields are added (§3).
- How many next actions a line holds.
- What standard error holds.

## 12. Laws

Each law names what holds it.

| # | Law | Held by |
|---|---|---|
| F1 | **One line, always.** Every invocation is answered with exactly one line on standard output that is of the form of §2 and within the bounds of §10, and the process exits with the class of its code: an invocation of a leaf, one that names no leaf, one with an option or a variable that is not understood, and one whose server does not answer | the command line's census, which runs every leaf of the tree and provokes every reason that each leaf lists, and reads standard output and the exit |
| F2 | **A problem is carried whole.** A server's problem reaches the line with its class, its reason, its details and its fix as the server gave them, but for details that are cut to the bound (§10) | the census, with a server planted to answer each reason of the API's list |
| F3 | **A leaf says what it is.** Every leaf's description is of the form of §7, its examples run as they are written, its result passes the schema that it states, and the reasons that it lists are those that an invocation of it meets | the census, each of whose checks finds a leaf that was planted wrong |
| F4 | **No secret among an invocation's words, and none in a line.** No leaf takes a credential as an argument, and no line, no rendering and nothing on standard error holds one | the census, with a planted credential in the variable and in the file, which reads every line, every rendering and standard error for it |

## 13. Words

| Word | Meaning |
|---|---|
| **command line** | the program `kinegraph`, as whoever runs it meets it |
| **invocation** | one running of the program: its name, and the words that it is given |
| **leaf** | one thing that the program does, named by its path in the tree |
| **tree** | the leaves of a build, in their order |
| **line** | the one JSON object that the program prints for an invocation |
| **refusal** | a line whose `ok` is `false`: what the program prints where it did not do what was asked, or judged a no |
| **code** | a refusal's class, one of seven, which sets the exit class |
| **exit class** | one of the eight numbers that the process ends with |
| **next action** | an invocation that may follow, written so that it runs as it is |
| **description** | what `describe` returns: of the program, or of a leaf |
| **rendering** | what a person is shown instead of the line |

| Not said | Said |
|---|---|
| command, of the program's | a leaf. A *command* is the machine's (machine §3) |
| output, of the program's | the line. An *output* is a run's (document §6) |
| setting, of a variable that a leaf reads to find its server | a variable. A *setting* is a server's (settings §1) |

## Why

**Why one line, and always JSON.** The program's first reader is another program: an agent, a script, a job. A reader that must tell a table from a sentence from a trace guesses, and a line that is cut by a pipe's reader is cut whole or not at all. A person asks for the rendering, which is made from the same line.

**Why a leaf that judges says `false` for a no.** A caller that reads one field must be able to go on where it says `true`. Were a refused document a result, an agent that read `ok` alone would deploy it. The API answers a deployment of that document with a problem, so the leaf that checks it and the leaf that deploys it would also disagree about whether the same findings are a refusal.

**Why a server's problem is carried whole.** A reason that had one name at the server and another at the command line would have to be learned twice, and the two lists would drift. Carried whole, the server's own list of reasons is the command line's.

**Why no field says that a refusal may be tried again.** The code `transient` says it, and a second field that said it again could disagree with the first.

**Why a secret is never an argument.** The words of an invocation are shown to every user of a machine by its list of processes, and they stay in a shell's history. A variable and a file are read by the program alone.

**Why a refusal is small, and a result bounded.** An agent pays for every byte that it reads, with the attention that it has for the rest of its work. A leaf that could print a megabyte would be run once and avoided after. The bound makes every leaf safe to try, and `--out` gives the whole to a caller that wants it.

**Why no next action holds a caller's word.** A next action is run as it is written. A word that the caller gave, put back into an invocation, is a way to have the program write one that the caller did not mean.

**Why the destructive leaves want `--yes`, and no leaf asks.** A program that waits for a key hangs an agent. A refusal that says what would happen, and how to confirm it, serves an agent and a person alike.
