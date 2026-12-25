# Starting a run

How a run comes to exist: what a start carries, how it is judged, what makes a repeated start count once, and the door at which a request from outside becomes a start. This page builds on [the document](document.md), which says that a run starts from one trigger (§5), on [the machine](machine.md), which says that a start is judged before the run exists (§2), and on [the kinds](kinds.md), which state two triggers (§7). It states the third, `on_webhook`. It uses their words and those of the [foundations](foundations.md), and intake's.

## 1. A start

A *start* asks for one run of a workflow. It names the space and the workflow, by its name, and it carries an event. It may carry a key (§3) and labels.

A start comes one of four ways, and each has its kind of trigger:

| The start comes from | Its trigger | Its event | Its key |
|---|---|---|---|
| a caller, by the workflow's name | `on_start` | what the caller gives, and an empty object where it gives nothing | what the caller gives, or none |
| a call node of another run | `on_call` | the call's `arguments` | the called run's key (machine §4) |
| a request at the door | `on_webhook` (§4) | the request's body | what the trigger's `key` gives, or none |
| an event that a provider hands in | a trigger of the provider's kind ([providers](providers.md) §6) | the event | what the trigger's `key` gives, or the event's own id |

Where more than one trigger of a workflow takes a start by name, the start says which, by the trigger's id (document §5). A request at the door names its trigger by a slug (§4).

A start runs the revision of the workflow that is live at the instant at which the start is taken, and the run keeps it (manifest §5).

**Labels.** A *label* is a name with a text for its value. A start may carry labels, and a principal that has the permission to label a run (access) may add one later. runs keeps a run's labels with its record, and runs are found by them. The machine never reads a label, so none changes what a run does. A label's name is written as a space's name is ([principals](principals.md) §1), and its text is held to a value's bound ([bounds](bounds.md) §1). Nothing else bounds a run's labels (bounds §4).

## 2. How a start is judged

A start is settled in this order, at the first step that settles it. What steps 3 to 5 work out, the machine's own code works out, with no run yet (machine §2).

1. **Its key, where the start carries one already:** a caller's, or a call's. A start whose key names a run is answered with that run (§3).
2. **Its workflow and trigger,** `workflow`. The start is refused where no workflow of that name is live in the space, where the workflow has no trigger that takes a start this way, where the start names a trigger that is not one of them, or where more than one of them takes it and the start names none (§1).
3. **Its event,** `event`. The start is refused where the event does not pass the trigger's `event_schema` or a value's bound ([bounds](bounds.md) §1).
4. **Its key, where the trigger works one out** (§4.1), `key`. The start is refused where `key` cannot be worked out, or gives anything but a text of at least one character. A start whose key names a run is answered with that run.
5. **Its input,** `input`. The start is refused where `input_mapping` cannot be worked out, or where the input does not pass the workflow's `input_schema` or a value's bound ([bounds](bounds.md) §1).

A refusal says which step it is, by the name that the list gives the step, with the violation where there is one (types §2.5). A start that is refused makes no run, and runs keeps nothing of it. One that passes every step becomes the first occurrence of a new run, `started`. A run's id is made by the server that takes its start: a UUID of version 7 (RFC 9562), written in lower case. It names the run in its space, and a reader reads nothing from it.

**A live revision that the server's build does not take refuses no start.** A newer build deployed it ([versions](versions.md) §5). The server answers `unavailable` (API §4), and a server of that build takes the same start.

## 3. A key

A start's key is a text of at least one character. A caller chooses it, a trigger at the door works it out from the event (§4.1), and a called run's is the key of the command that starts it, as the machine page writes it (machine §4).

**In a space, a workflow's name and a key name at most one run, for as long as that run's record is kept.** How long that is, the [record](record.md) page says (§5).

A start whose key names a run makes none. It changes nothing, whatever it carries, and it is answered with that run, whether the run is live or has ended. This is L4's rule for an occurrence, kept for a start: the first counts. Two starts with one key that arrive at one instant make one run, and each is answered with it.

A start with no key always makes a run. A workflow's keys are one set, whichever of its triggers a start came by: a start by name whose key is one that a trigger at the door worked out is answered with that delivery's run.

So a caller that sends a start again, because it could not tell whether the first arrived, sends it with the same key and gets the same run. What it gets does not depend on what became of the workflow since: the key is looked up before the workflow is (§2), so the run is named though a newer revision is live, or none. A caller that wants a second run for the same thing, after the first has ended, gives it another key.

A key that a trigger works out is the live trigger's to work out. A delivery that is sent again after its trigger changed is judged by the trigger as it is then.

## 4. The door

`on_webhook` is a trigger that takes a request from outside. The server takes such a request at the address `/v1/hooks/{space}/{slug}`, which holds the space and a slug. A request whose sender is proven is a delivery, in [intake](intake.md)'s sense, and a delivery that passes the rest of the door's checks is a start. The slug in the address is compared with a trigger's exactly as written.

### 4.1 What `with` takes

Beside `event_schema` and `input_mapping` (document §5):

| Field | What it holds | Where left out |
|---|---|---|
| `slug` | the name by which the door finds the trigger: groups of lower-case letters and digits, joined by single dots or hyphens, 128 characters at most | required |
| `methods` | the methods of request that the trigger takes, of `POST`, `PUT` and `PATCH`; at least one | `["POST"]` |
| `auth` | how a request proves its sender (§4.2) | required |
| `key` | a value that reads `event` and gives the start's key (§3). It takes an expression | the start has no key |

The event is the request's body, read as JSON, and an empty body is an empty object. The trigger emits it on `main` as every trigger does.

### 4.2 Proof of the sender

`auth` is an object with exactly one of two keys. Each names a secret by its name, as a literal text, written as a document writes one (document §4). The door finds the value as a worker's library does ([worker](worker.md) §2), in the folder of the space that the request's address names, under the folder that the setting `secrets` names ([settings](settings.md) §2), at each request, and keeps it nowhere.

**`bearer`** holds `secret`. A request passes where its `Authorization` header holds the word `Bearer`, in any case of letters, a space, and the secret's value. Spaces and tabs around what the header gives there are taken off before it is compared, and nothing is taken off the secret's value.

**`hmac`** holds:

| Field | What it holds | Where left out |
|---|---|---|
| `secret` | the name of the secret that signs | required |
| `algorithm` | `sha256` or `sha1` | `sha256` |
| `header_name` | the header that holds the signature | `X-Signature-256` |
| `signature_format` | how the signature is written: `hex`, `base64` or `github_v1` | `github_v1` |
| `signed_payload_format` | what is signed: `body_only`, `slack_v0` or `stripe_v1` | `body_only` |
| `timestamp_header` | the header that holds the instant of signing, in seconds | none |
| `timestamp_tolerance_seconds` | how far that instant may be from the door's clock, 0 or more | 300 |

A request passes by these steps, and fails at the first that does not hold:

1. The header that `header_name` names is there.
2. *The instant of signing* is found. With `stripe_v1` it is the first `t=` field of the signature's header. Otherwise, where `timestamp_header` is set, it is that header's value. Otherwise there is none. Where one is looked for, it is there and is written in digits alone.
3. Where there is an instant of signing, it differs from the door's clock by no more than the tolerance, earlier or later.
4. *The signed bytes* are the body's bytes with `body_only`; the text `v0:`, the instant, `:` and the body with `slack_v0`; and the instant, `.` and the body with `stripe_v1`.
5. *The expected signature* is the HMAC of the signed bytes, with the algorithm, under the secret's value as UTF-8. It is written in lower-case hexadecimal with `hex` and `github_v1`, and in padded base64 with `base64`.
6. *The signatures given* are read from the header. With `hex`, the value with one leading `sha256=`, `sha1=` or `v0=` taken off, in lower case. With `base64`, the same, with its case kept. With `github_v1`, where the value holds a comma or opens with `t=`, the value of each of its `v1=` fields, in lower case, and otherwise as with `hex`. There is at least one.
7. One of the signatures given equals the expected one.

Every comparison with a secret, or with what is made from one, takes the same time whatever the two hold, and every signature given is compared.

A request that does not pass is told which step did not hold, and nothing of what was expected. Where the server finds no value of the secret, or an empty one, no request passes: the server says so in its own log, and tells the sender no more than that the request did not pass.

### 4.3 The checks, in order

| # | The request is refused where | Status | Refused as |
|---|---|---|---|
| 1 | no live trigger in that space has that slug | 404 | `not_found` |
| 2 | its method is not among the trigger's `methods` | 405 | `method_not_allowed` |
| 3 | it names a media type that is neither `application/json` nor one that ends in `+json`. A request that names none is read as JSON | 415 | `unsupported_media_type` |
| 4 | its body is longer than 1,048,576 bytes | 413 | `too_large` |
| 5 | it does not prove its sender (§4.2) | 401 | `sender_unproven` |
| 6 | its body is not JSON, or nests deeper than 256 ([bounds](bounds.md) §1) | 400 | `malformed` |
| 7 | the start is refused (§2) | 422 | `start_refused` |

Each refusal is written as a problem, with the reason that the table names ([API](api.md) §4).

A request that passes check 5 is a delivery, and intake records it, whatever follows. One that fails an earlier check is no delivery, and intake keeps nothing of it but a count.

A delivery that passes every check is a start. Its verdict (foundations §5) is `started` where the start made a run, and `duplicate` where its key named one already (§3). The door answers both with status 200 and an object of two keys, the verdict and the run's id: `{"verdict": "started", "run": "…"}`. A delivery that fails check 6 or 7 is a rejected delivery, and its verdict is `rejected`, with why.

**What intake keeps of a delivery:** an id, which intake gives it; the trigger that it was for, the instant, its verdict, its key where it had one, and the run that it started or found. It keeps a delivery for the time that its space's records are kept, counted from the delivery's own instant, as an act is kept ([record](record.md) §5), and it keeps the key no longer than the record of the run that the delivery started or found. It keeps the body of a rejected delivery, so that what the sender got wrong can be seen, and of no other: a run keeps its own event.

### 4.4 Registrations

intake keeps one registration for each `on_webhook` trigger of a live revision, and the door finds a trigger by it. Registrations follow what releases changes: a deployment that makes a revision live makes its registrations and ends those of the revision before it, and a workflow that is retired loses its own.

In a space, no two live triggers share a slug. The check refuses two in one document (§5), and releases refuses a deployment that would make two workflows share one.

## 5. What the check refuses

Beside what the document page and the kinds page refuse, the check refuses an `on_webhook` in which:

1. `slug` is left out or is not written as §4.1 says, or another `on_webhook` of the document has the same one;
2. `methods` is empty, names a method twice, or names one that is not of the three;
3. `auth` is left out, or holds anything but exactly one of `bearer` and `hmac`, or names no secret, or names one as a document could not (document §4);
4. `signed_payload_format` is `slack_v0` and `timestamp_header` is left out, or it is `stripe_v1` and `signature_format` is not `github_v1`, so that no instant of signing could be found, or `timestamp_tolerance_seconds` is below 0;
5. `key` holds a read of anything but `event`, or the check can prove that it does not give a text (types §2.4).

## 6. Laws

Where a law has a holder in this build, its cell names it after "so far", and the change that builds another names it in this table.

| | Law | Held by |
|---|---|---|
| S1 | **A key, one run.** In a space, a workflow's name and a key name at most one run while that run's record is kept, however many starts carry the key and whenever they arrive | a suite of properties over each store, with starts that race; so far the clause `Named` of the suite of the port that keeps runs, which `an_adapter_that_keeps_to_the_port_passes` runs over an adapter of the port's own tests that keeps in memory, `over_a_file_it_keeps_to_the_port_of_the_runs` over SQLite in a file, and `an_adapter_with_a_fault_breaks_its_clause` holds to it: a start whose key names a run is answered with that run; `of_two_started_at_once_with_one_key_one_is_kept_and_the_other_named`, one race of two starts over SQLite, each on a connection of its own; and a start made from inside another at each instruction that SQLite runs for it, by `a_start_finds_and_keeps_in_one_transaction`; and `a_start_whose_key_names_a_run_is_answered_with_that_run_and_makes_none` and `a_start_whose_key_is_kept_first_by_another_is_answered_with_that_run`, over the use case that starts; with no generated starts, and no race of more than two |
| S2 | **No proof, no delivery.** No request becomes a delivery, and none starts a run, before its sender is proven | the door's cases, one for each check of §4.3, each with the checks before it passing |
| S3 | **One verdict.** Every delivery has exactly one verdict, and a delivery whose verdict is `started` or `duplicate` names exactly one run | a suite of properties over the door |

S1 is runs' to keep, and S2 and S3 are intake's.

## 7. Words

These add to the words of the pages that this one builds on.

| Word | Meaning | Whose |
|---|---|---|
| **start** | a request for one run of a workflow | runs |
| **label** | a name with a text, which a run keeps and by which runs are found | runs |
| **slug** | the name by which the door finds a trigger | intake |
| **door** | where the server takes requests from outside for `on_webhook` triggers | intake |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| idempotency key | key |
| dedupe, of a start | a start whose key names a run is answered with it |
| endpoint, of a trigger | the door, and the trigger's slug |
| nonce | the instant of signing, and its tolerance |

## Why

**Why a key holds for as long as the record is kept, and not only while the run is live.** A caller sends a start again when it cannot tell whether the first arrived. If the key were free again once the run ended, a run that ended quickly would be made twice by exactly that caller. A rule that holds only while a run is live is one that a caller cannot rely on without knowing how long the run takes.

**Why the first start counts, whatever a later one carries.** The other rule, to refuse a start whose key is known and whose event differs, needs the first event kept and compared for as long as the key is. The first start has already had its effect, and the caller of the second is told which run it was.

**Why a key that the caller gave is looked up first.** A caller sends a start again to learn what became of the first. Judged first, the reply would change with the workflow: a start that made a run would be refused a day later, because a newer revision asks more of its event or because the workflow was retired, and the caller would take a run that exists for one that was never made.

**Why `auth` is required.** An address that starts runs for whoever finds it is not a trigger that an author would choose knowingly, and a default that allows it is how one is made unknowingly. A sender that cannot sign can present a credential, as `bearer`.

**Why the sender is proven before the body is read.** What an unproven sender sent is read as bytes, to check the signature, and as nothing else. No parser, schema or expression is given input from a sender that nobody has named.

**Why only a proven request is recorded.** Keeping every request would let anyone fill the store by asking. Counted, an unproven request costs a number.

**Why the event is the body alone.** A trigger's event is what the rest of the document reads, and a schema can be stated for a body. What a sender's headers hold beyond the proof differs from one sender to the next, and nothing in a document reads them.
