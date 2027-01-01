# The API

How a client asks a server over HTTP, and how it is answered: the form of a request, the order in which one is judged, the form of a refusal, and every call that a server takes. This page is no single context's contract. Each call belongs to the context under whose name it stands, and what it does is said on that context's pages: [starting a run](starts.md), [the record](record.md), [the worker](worker.md), [deployments](deployments.md), [providers](providers.md) and [principals](principals.md). This page says how each is asked and answered, and it uses their words. A server's own pages ask through it as every other client does, and have no call of their own.

## 1. A request and its reply

**A call is asked with `POST`,** at `/v1/spaces/{space}/{context}/{call}`: the space's name (principals §1), the context that the call is of, which is `runs`, `releases`, `intake` or `access`, and the call's name. So the address alone says in which space a request asks, and for what. Everything else that it says is in its body. One call, which asks who its principal is, names no space (§7.4).

**A body is one JSON object,** in UTF-8, and an empty body is read as an empty object. No object in it names a key twice. A request names the media type `application/json` or one that ends in `+json`, and one that names none is read as JSON, as at the door (starts §4.3). A body is 2,097,152 bytes at most, which is twice what a value may be, so that a value at its bound reaches what validates it ([bounds](bounds.md) §1). It is 16,777,216 for `deploy` and `plan`, which carry a space's documents and their manifests.

**A server refuses what it does not know, and a client ignores it.** A body that holds a member that its call does not take is refused (§4), so a misspelt member is never read as one that was left out. A reply may hold a member that its client does not know, and the client reads past it (§9).

**A request that is done is answered with status 200** and one JSON object, as `application/json`. Every other reply is a refusal, and its body is a problem (§4). There are four exceptions: the two routes of signing in that send a browser on (§7.4), the files of the server's own pages, each in its own media type (§2), the route of the metrics, which answers in a text format (§7.5), and the call that follows a run, which answers with a stream (§6).

**What is not there is left out.** Where this page or another says that a member is there where something holds, the member is left out wherever it does not, and is never written as null. Null is written only where a page gives it as a value. An instant is written as the types page says (types §2.6): text in the form of RFC 3339, in UTC.

## 2. The routes that ask no credential

| Route | What it answers |
|---|---|
| `GET /livez` | status 200 and an empty object, for as long as the server runs |
| `GET /readyz` | the same where the server reaches its store and no `SIGTERM` has told it to stop. `unavailable` (§4) where it does not reach its store, and for as long as a server that `SIGTERM` told to stop still serves |
| `GET /v1/describe` | the program's description: the object that `kinegraph describe` gives under `program` ([command line](cli.md) §7) |
| `GET /`, and `GET` of each file of the server's own pages | the pages' files, which hold nothing of any space |
| `GET /v1/reasons`, `GET /v1/reasons/{reason}` | the reasons, or one of them (§4) |
| `GET /v1/access/sign-in`, `GET /v1/access/sign-in/callback`, `POST /v1/access/sign-out` | signing in, which a browser does by the first two by itself, and signing out (§7.4) |
| the door, `/v1/hooks/{space}/{slug}` | a request from outside, which its trigger proves and which the door judges in its own order (starts §4.3) |

Every other request is judged as §3 says.

## 3. How a request is judged

A request is judged in this order, and refused at the first check that it fails. The order is the one that access states (principals §4), with the route and the body where each is read.

| | What is judged | Refused as |
|---|---|---|
| 1 | **Its credential** (principals §2), and with it the origin rule below | `unauthenticated`, `credential_refused`, `keys_unavailable`, `foreign_origin` |
| 2 | **Its route:** its method and its address name a call | `unknown_route` |
| 3 | **Its space:** its principal has a role in the space that the address names | `not_found` |
| 4 | **Its permission:** that role holds the permission that the call needs | `forbidden` |
| 5 | **Its body:** its media type, then its length, then that it is a JSON object, then its `protocol` where the call carries one (worker §3), then that it holds what the call takes and nothing else | `unsupported_media_type`, `too_large`, `malformed`, `version_unspoken` |
| 6 | **What it asks,** as the call's own page judges it. What it names and is not in the space is `not_found` | the call's own |

So a request with no good credential learns nothing, not even whether its address names a call. One for a space that is not its principal's is answered as it would be were the space empty, whatever its body holds. And nothing of a body is parsed or kept for a principal that may not make the call.

**The origin rule.** A browser sends the header `Origin` with every `POST` that a page makes, and a page of another origin can make one with no leave of the server's. So a request whose principal does not come from the `Authorization` header is judged by where it comes from:

- one that presents a session is refused as `foreign_origin` where it has no `Origin` header, or one that is not the server's own address;
- one that would be given the development identity is refused so where it has an `Origin` header that is not the server's own address. The [command line](cli.md) sends none (§6 there), and passes, as does any client that sends no `Origin` header.

*The server's own address* is the scheme, the host and the port at which the settings say that the server is reached (`address`, [settings](settings.md) §2). Where they say none, a server in development mode takes `http://localhost` and, of `http://127.0.0.1` and `http://[::1]`, the one at which it listens, each with the port that it listens on where that is not the scheme's own. An `Origin` header is the server's own address where it is the same text as the address, or as either address of a server in development mode, with the case of letters ignored, so the settings write the address as a browser writes it.

## 4. A problem

A refusal is answered with a *problem*: a JSON object in the form of RFC 9457, as `application/problem+json`. It has these members, and no other:

| Member | What it holds |
|---|---|
| `type` | `/v1/reasons/` and the reason, a reference that the server itself answers (§2) |
| `status` | the reply's status |
| `title` | the reason's sentence, which is the same each time |
| `code` | the reason's class (below) |
| `reason` | the reason: the fixed name of why the request was refused |
| `details` | an object with what this refusal says beyond its reason, under the keys that the reason states in the table below, and an empty object where it states none |
| `fix` | one sentence that says what the client does next, the same each time for a reason |

A problem holds no sentence that is written for the one refusal. What differs from one refusal to the next is in `details`, under keys that are stated, so a client never reads a message to find out what happened.

**A reason has one of six classes,** which says what its client may do, and which the [command line](cli.md) gives an exit class (§4):

| Class | The client |
|---|---|
| `unauthenticated` | presents a credential, or a good one |
| `not_found` | named something that is not there for it |
| `invalid_input` | sent a request that is not written as the server takes it, and mends the request |
| `refused` | was understood, and asked for what may not be done as things stand |
| `transient` | may make the same request again |
| `generic` | met a fault of the server's own |

These classes, and the two values of a reason's `answers` (below), are closed: a reason that a later server adds has one of each (§9).

**The reasons** are one list. `GET /v1/reasons` answers `items`: each item holds `reason`, the reason's name; `status`; `code`, its class; `title`; `details`, the keys of its details as a list; `answers`, who can clear it, `caller` or `server` ([command line](cli.md) §2); and `fix`. `GET /v1/reasons/{reason}` answers one item. A name that is no reason names no route, and the request is judged as any other that names none (§3). A reason's name is lower-case words joined by underscores.

| Reason | Status | Class | Answers | A request is refused so where | `details` |
|---|---|---|---|---|---|
| `unauthenticated` | 401 | `unauthenticated` | `caller` | it is to present a credential and presents none (principals §2.5) | |
| `credential_refused` | 401 | `unauthenticated` | `caller` | its credential fails a check | `check`, the check's name (principals §2.1, §2.3) |
| `keys_unavailable` | 503 | `transient` | `caller` | the server cannot read the identity provider's keys | |
| `foreign_origin` | 403 | `refused` | `caller` | the origin rule refuses it (§3) | |
| `unknown_route` | 404 | `not_found` | `caller` | its method and its address name no route | |
| `not_found` | 404 | `not_found` | `caller` | its principal has no role in the space, or what it names is not in the space; or, at the door, no live trigger of the space has the slug (starts §4.3) | |
| `forbidden` | 403 | `refused` | `server` | its principal's role does not hold the permission that the call needs; or, at the route of the metrics, its credential is not for every space ([security](security.md) §5) | `permission`, and `role`, which a credential for some spaces is not told at the route of the metrics |
| `unsupported_media_type` | 415 | `invalid_input` | `caller` | it names a media type that is not JSON | |
| `too_large` | 413 | `invalid_input` | `caller` | its body is longer than its route takes (§1; at the door, starts §4.3) | `limit_bytes` |
| `malformed` | 400 | `invalid_input` | `caller` | its body is not JSON, or nests deeper than 256 (bounds §1); or, at a `POST` route other than the door, its body is no object, names a key twice in one object, lacks a member that its route needs, or holds one that its route does not take or does not take so | `at`, a JSON Pointer (RFC 6901) to the position in the body; `expected`, what its route takes there; and `found`, the kind of value that is there, or `not JSON` where the body is not JSON. For a key that is named twice, `at` is that key's position, and `found` is the kind of the value at its second naming. They are said as a violation says them (types §2.5), and never hold the value |
| `version_unspoken` | 400 | `invalid_input` | `caller` | its `protocol` is a version that the server does not speak (worker §3) | `speaks`, the versions that it does |
| `start_refused` | 422 | `refused` | `caller` | a start is refused (starts §2) | `step`, and `violation` where there is one |
| `deployment_refused` | 422 | `refused` | `caller` | a deployment is refused (deployments §8) | `stage` and `reasons` (§7.2) |
| `run_live` | 409 | `refused` | `caller` | it asks to delete the record of a run that is live (record §5) | |
| `not_open` | 409 | `refused` | `caller` | it names no open approval and no held firing, or gives what it names an answer that is not one of its own (§7.1) | |
| `answer_refused` | 422 | `refused` | `caller` | the `value` that it gives a question does not pass the question's `answer_schema` (§7.1) | `violation` |
| `method_not_allowed` | 405 | `invalid_input` | `caller` | at the door: its method is not among the trigger's (starts §4.3) | |
| `sender_unproven` | 401 | `unauthenticated` | `caller` | at the door: it does not prove its sender (starts §4.2) | `step`, the number of the step that did not hold, where the proof has steps |
| `unavailable` | 503 | `transient` | `caller` | the server could not finish what was asked, or holds as many requests open as it may (§6). It may have been done or not, and §8 says what the same request does when it is made again | |
| `internal_error` | 500 | `generic` | `server` | the server met a fault of its own | |

A 401 that §3 gives carries the header `WWW-Authenticate: Bearer`, and a 405 the header `Allow`, as HTTP asks. A 503 that §6's bound gives carries the header `Retry-After`, as that section says.

## 5. Lists

A call that answers a list takes two members beside its own: `limit`, from 1 to 100, which is 50 where left out; and `after`. It answers `items`, in the order that the call states, and `next` where more remain. `next` is a text that the server made. A client sends it back as `after`, exactly as it came and with the same other members, and is answered with the items that follow.

An item of a list is never a whole payload: a run comes without its input and its output, and a deployment without its evidence. Each is read whole by the call that reads one.

## 6. Requests that wait

There are two ways to wait for something: a request that the server holds, which is answered once, and a stream, in which the server goes on answering.

**A held request.** Two calls take `wait_seconds`, from 0 to 60, which is 0 where left out: `take` (worker §5) and `read` (§7.1). The server answers as soon as it has what was asked for, and when the time is up it answers with nothing new. It may answer so before the time is up, and the client asks again. Whoever runs the server sees that what stands in front of it leaves a request open for longer than the server may hold one, since behind something that ends a request sooner a held request gets no reply of the server's.

**A stream.** One call, `follow` (§7.1), is answered with a *stream* of a run's updates. The request is judged as every request is (§3), and one that is refused is answered with a problem. One that is done is answered with status 200 and a body that stays open, of the media type `text/event-stream`, in the format of server-sent events that the HTML standard states. A reader *holds* a number: the request's `after`, and from then on the `number` of what it was last sent. A reader whose request gives no `after` holds none, and is sent the whole record at once (§7.1). The server writes three things into a stream. The first two are what the format calls events, and the third is none:

| What | How it is written | When |
|---|---|---|
| the record, or an update | an event with no name: a line `data:` with one JSON object, written as `read` writes it (§7.1), with neither a line feed nor a carriage return in it, and an empty line | the record at once, where the reader holds no number; an update whenever the record's number is greater than the number that the reader holds |
| the end | an event that is named `end`: a line `event: end`, a line `data: {}`, and an empty line | once, where the record shows that the run has ended, after what the reader lacked of the record. The server then closes the stream |
| a line that says nothing | a line that holds a colon alone, which the format reads as a comment, and a reader ignores | when the stream opens with nothing to send, and then whenever 15 seconds have passed with nothing sent |

An update says what is true when it is made (record §7). So several writes of a record may come as one update, and the server keeps no update back for a reader that reads slowly: it makes the next when the last has gone.

**A stream that closes with no end says nothing of the run.** A server may close a stream at any time. It closes one at the instant from which the credential that opened it would be refused as expired (principals §2.1), so no stream outlives the instant at which its credential expires. A credential that has no such instant closes none. A reader that has been sent nothing for 45 seconds takes the stream as broken. What goes wrong once a stream is open closes it, since a reply that has begun can hold no problem. In each case the reader asks again, with the number that it holds as `after`. It then has missed nothing (record §7, R3), or is answered with the problem.

The reply carries `Cache-Control: no-store`, so that nothing in front of the server keeps it, and `X-Accel-Buffering: no`, which tells a proxy that reads that header, as nginx does, not to hold the reply back. Whoever runs the server sees that nothing else in front of it holds back a reply of this media type: behind something that does, a reader is sent nothing, and takes each stream as broken.

**What a server holds open is bounded.** A server holds at most as many requests open at one time as its setting `held` says, 500 where nothing else does ([settings](settings.md) §2): held requests and streams together. A `take` or a `read` whose `wait_seconds` is more than 0, and a `follow`, is judged as every request is (§3), its sixth check among them: what it names and is not in the space is `not_found`. Where the server then already holds that many, it refuses the request at once as `unavailable`, with the header `Retry-After: 15`. Nothing of the request was done. Beside what it holds open, a server keeps room for 128 connections on which it answers requests at once, the routes of §2 among them, and what is held open takes none of that room, where the system lets the server open that many files beside what it holds open and the files that it opens for itself (settings §4). A connection past those 128 waits until one of them closes. The server counts nothing else of a request: one that it answers at once holds nothing open, and no count is kept of who asks.

## 7. The calls

In the tables, a member with `?` may be left out, and the permission is the one that the call needs (principals §3). Which calls are kept as acts, access says (principals §5).

### 7.1 runs

| Call | Permission | Its body holds | It answers |
|---|---|---|---|
| `start` | `start` | `workflow`, a name; `event?`, an object; `key?`, a text of at least one character (starts §3); `labels?`; `trigger?`, a trigger's id (starts §1) | `verdict`, which is `started` or `duplicate`, and `run`, the run's id, as the door does (starts §4.3) |
| `find` | `read` | what the runs are found by (below), and a list's members (§5) | a list of runs, newest first by the instant at which they started |
| `read` | `read` | `run`; `after?`, a record's number; `wait_seconds?` | the record, or an update (below) |
| `follow` | `read` | `run`; `after?`, a record's number | a stream of the run's updates (§6) |
| `message` | `message` | `run`; `id`, the message's id, a text of 1 to 128 characters; `receive`, a receive's name, or `node`, `tag` and `name`, a process's firing and the message's name; `payload`, held to a value's bound (bounds §1) | `verdict`, by the name that the foundations give it (§2.5), and `violation` beside `violated` |
| `stop` | `stop` | `run` | `status`, the run's status as it then stands |
| `answer` | `answer` | `run`; `node` and `tag`, the firing; `id?`, the id that the firing's turn gave an approval that it asked for, left out for an approval node's own; `answer`, which is `approve` or `reject` of an approval that is no question, `provide` or `decline` of a question, and `again` or `fail` of a held firing; `value`, with `provide` alone; `comment?`, with an approval's answer alone, a question's too | an empty object |
| `label` | `label` | `run`; `labels`, an object of names with their texts | `labels`, all that the run then has |
| `delete` | `delete` | `run` | an empty object |
| `take` | `work` | `protocol`; `name` and `build`, the worker's; `kinds?` and `namespaces?`, lists of which at least one holds something; `max_jobs`, from 1 to 100; `wait_seconds?` | `jobs`, a list of what a worker is handed (worker §2), which may be empty |
| `beat` | `work` | `protocol`; `key` and `attempt` | `verdict`, which is `go_on`, `stop` or `unknown` (worker §3) |
| `settle` | `work` | `protocol`; `key` and `attempt`; and exactly one of `result` and `failure` (worker §3) | `verdict`, which is `accepted`, `ended`, `unknown` or `violated`, and `violation` beside `violated` |
| `workers` | `read` | a list's members | a list of the workers that are seen (below), by their names |

**`start`.** A start by name is judged as every start is (starts §2). `labels` is an object of names with their texts. A start that is refused is `start_refused`, and its `step` is the name that the starts page gives the step.

**`find`.** These members say which runs are found (record §6), and several together find the runs that fit them all:

| Member | Finds the runs |
|---|---|
| `workflow?` | of the workflow of that name |
| `revision?` | that started from that revision |
| `status?` | whose status is one of the list |
| `labels?` | that have each label of the object, with its text |
| `key?` | whose key it is |
| `caller?` | that the run of that id called |
| `started_from?`, `started_before?` | that started at the first instant or after it, and before the second |
| `open?` | that wait for something whose `open` is one of the list's words (record §2.6) |

Each item holds the run's own fields (record §2.1) without `input` and `output`. Beside an open `approval` it holds `asked`, and beside an open `held_firing` the `failure` of the firing's last attempt, as the record has them (record §2.2, §2.3, §2.7). So what waits for a person in a space is read with one request.

**`read`.** A record and an update are written alike:

| Member | What it holds |
|---|---|
| `number` | the record's number |
| `run` | the run's own fields (record §2.1), with their `changed` |
| `firings`, `tokens`, `messages`, `receipts`, `asked_jobs`, `asked_approvals`, `turn_summaries` | the record's other parts (record §2.2 to §2.5, §2.7, §2.8), each kind as a list |

With no `after`, the reply is the whole record. With `after`, it is the update: `number`, and of the rest what changed after that number alone (record §7), so `run` is left out where the run's own fields did not change, and a list may be empty. An `after` past the record's number is answered so too: with the record's `number`, which is below it, no `run`, and every list empty. With `after` and `wait_seconds`, the server holds the request until the record's number is greater than `after` (§6). `wait_seconds` with no `after` is `malformed`.

**`follow`.** The reply is a stream (§6). With no `after`, its first event holds the whole record, which is written as an update is. With `after`, it holds the update for that number, as soon as there is one. Each update after it is for the number of the one before. Whether a run has ended is read from its record, so the end never comes before the update that shows the ending. A run whose record shows that it has ended is followed like any other: the reader is sent what it lacks, where it lacks something, and then the end. After the end a record changes in its labels alone (R4), and a reader that wants them reads again.

**`message`.** The principal is the message's sender. A run that has ended, or that was asked to stop, is answered `run_ended`, as the foundations say, and a run that is not in the space is `not_found`.

**`stop`.** A stop of a run that was asked to stop already, or that has ended, changes nothing, and is answered like the first.

**`answer`.** The principal is who answered. An answer that names no open approval and no held firing, or one that gives what it names an answer that is not one of its own, is `not_open`: `approve` and `reject` are the answers of an approval that is no question, `provide` and `decline` those of a question, and `again` and `fail` those of a held firing. A `provide` whose `value` does not pass the question's `answer_schema` is `answer_refused`, with the violation, and the question stays open (machine §5.6). Any other answer counts, and it is the first that does: a later one finds nothing open (kinds §6, machine §5.3). The record then says how the approval ended, or how the held firing went on, and who answered.

**`label`.** Each label of the body is put on the run, and takes the text of one of its name that the run had. No call takes a label off.

**`delete`.** The record is removed as the record page says (§5). Of a live run it is `run_live`.

**The worker's three calls** are the worker page's (§3), and `protocol` is the version that it states. `kinds` holds each kind and its version as a node writes them, such as `shop.refund@1`, and `namespaces` each namespace that the worker takes by (providers §4). A worker is *seen* while the server holds a `take` of its name open, and for 90 seconds after its last call. Of each that is seen, `workers` says the `name`, the `build`, the `kinds` and the `namespaces` of its last `take`, and `seen_at`, the instant of its last call. Under a runner that hands out jobs through queues of its own (worker §5), no worker makes these calls: a server of such a runner serves none of the three, and a request for one names no route there (`unknown_route`, §3). What the list then holds is that runner's to say ([Temporal runner](temporal.md) §9).

### 7.2 releases

| Call | Permission | Its body holds | It answers |
|---|---|---|---|
| `deploy` | `deploy` | what a deployment is given (below) | `number`, the deployment's, and `changes`, those that it made |
| `plan` | `plan` | the same | `changes`, those that the deployment would make; or `refusal`, the one that it would get |
| `deployments` | `read` | `workflow?`, a name; a list's members | a list of deployments, newest first. With `workflow`, those that changed that workflow |
| `deployment` | `read` | `number` | the deployment, with its evidence |
| `deployments_after` | `read` | `number`, which is 0 for the first; `limit?` | `items`, the deployments after that number, oldest first |
| `workflows` | `read` | a list's members | a list of the space's workflows, by their names: `name`, and `revision`, the digest of the live one, where one is |
| `revision` | `read` | `workflow` and `revision`, a digest | `document`, and `manifests`, a list of the manifests that the revision holds |

**What a deployment is given** (deployments §2):

| Member | What it holds |
|---|---|
| `workflows` | a list in which each item is an object with `document`, a document; or with `name` and `revision`, the digest of a revision that the workflow has |
| `manifests?` | a list of manifests |
| `prune?` | true where the deployment prunes |
| `labels?` | an object of names with their texts |
| `evidence?` | an object |

**A deployment** is written with `number`; `made_by`, a principal's name; `made_at`, an instant ([types](types.md) §2.6); `prune`; `labels`, where it has any; `evidence`, where it was given one; and `changes`. **A change** is written with `workflow`, a name; `change`, which is `added`, `retired` or `changed`; `revision`, the digest of the revision that is live after it, where one is; and beside `changed`, `differs`, an object with the three lists of what differs, `nodes`, `fields` and `kinds` (deployments §6).

**A refusal** is written with `stage` and `reasons`, by the names that the deployments page gives both (§8). Each reason holds `reason`, its name; `workflows`, the names of those that it is about, a list that is empty where it is about none, or about a document that states no name that can be read; `kind`, where it is about a manifest that states a kind and a version that can be read, as a node writes the two; and `finding`, where the check made it, as the check reports one (types §3). A deployment that is refused is `deployment_refused`, and the problem's `details` are this object. A plan of it is answered with status 200 and the same object as `refusal`: the plan was made, and says what the deployment would be told.

**`deployments_after`** is for a reader that keeps a list of its own (deployments §7). It reads on from the number of the last item that it was answered with, and a reply with no item says that it has them all. The call is no list of §5's: it takes `limit` as a list does, with the same bounds, and it takes no `after` and answers no `next`. Since the numbers have no gap, a reader that reads on so misses no deployment.

### 7.3 intake

| Call | Permission | Its body holds | It answers |
|---|---|---|---|
| `deliver` | `hand_in` | `protocol`; and `namespace`, `subscription`, `id` and `event` (providers §6) | `unlistened`, true or false, and `deliveries`, a list |
| `deliveries` | `read` | `workflow?`; `trigger?`, a trigger's id; `verdict?`; a list's members | a list of deliveries, newest first, each without its body |
| `delivery` | `read` | `id` | the delivery, with its body where intake kept one |
| `subscriptions` | `read` | `namespace?`; a list's members | a list of subscriptions, by their namespaces and then their keys |

**`deliver`** is the providers page's call, and `protocol` is the version that the worker page states. Where intake finds no trigger, `unlistened` is true and the list is empty. Otherwise the list holds one object for each delivery, in the order that the providers page gives: `workflow`, `trigger`, `verdict`, and `run` where there is one.

**A delivery** is written with `id`, which intake gives it; `workflow` and `trigger`; `at`; `verdict`; `key`, where it had one; `run`, where it started or found one; and beside `rejected`, `why`: the `reason` and the `details` that a problem would hold. A rejected delivery's `body` is what was sent, as text, with what is not UTF-8 in it written as U+FFFD.

**A subscription** is written with `key`, `namespace`, `kind`, `version`, `connection`, `config`, `state`, `id` and `error`, each where it has one, and `deployment`, the number of the deployment whose upkeep last settled it (providers §5).

### 7.4 access

| Route | Permission | Its body holds | It answers |
|---|---|---|---|
| `POST /v1/access/whoami` | none | nothing | `principal`, its name; `spaces`, a list of objects with `space` and `role`; and `every_space`, a role, where the credential is for every space (principals §3). Of the development identity, each role is written `dev`, which is no role |
| `POST /v1/spaces/{space}/access/acts` | `read` | `principal?`; `permission?`; `run?` or `deployment?`; a list's members | a list of acts, newest first: `principal`, `permission`, `run` or `deployment`, and `at` (principals §5) |
| `GET /v1/access/sign-in` | none | nothing. Its address may say `return_to`, a path of the server's own | sends the browser to the identity provider for people (principals §2.2) |
| `GET /v1/access/sign-in/callback` | none | what the identity provider sends | gives the browser the session, and sends it to `return_to`, or to `/` |
| `POST /v1/access/sign-out` | none | nothing | an empty object, and has the browser drop the session |

`whoami` names no space, so nothing is judged of it after its credential and its body. With a credential for every space, `spaces` holds each space in which something was deployed, with that role. The development identity is answered as a credential for every space is, with `dev` written where a role is written: it has every permission (principals §2.4).

The three routes of signing in are there where the settings mark an identity provider for people, and are `unknown_route` where they mark none. A `return_to` that is not a path opening with one `/` is `malformed`. A callback whose credential fails a check is `credential_refused`. `sign-out` asks no credential, and is judged by the origin rule as a request that presents a session is (§3).

### 7.5 The door, and the contexts that take no request

The door is a route of intake's, outside every space's address, and the starts page states it whole (§4). Its refusals are problems too, with the reasons that §4 lists for each of its checks.

**The server's metrics** are answered at `GET /metrics`, to a credential that is for every space with a role that holds `read`, in the text format that Prometheus reads. They are `forbidden` to any other, with the permission `read`, and with the role where the credential is for every space ([security](security.md) §5). The route names no space and takes no body, so nothing else of it is judged.

graphs and rehearsals take no request. A document is checked where it is: by the command line with no server, and by releases in every plan and every deployment (deployments §3). A rehearsal runs where its scenario is, and its result comes to a server as a deployment's evidence.

## 8. A request that is made again

A client that got no reply, or `unavailable`, cannot tell whether its request was done. This table says what the same request does when it is made again:

| The request | Made again |
|---|---|
| any call with the permission `read` or `plan` | changes nothing |
| `start` with a `key` | makes no second run, and answers `duplicate` with the first's (starts §3), of which it carries out nothing |
| `start` with no `key` | **makes another run.** A client that may have to ask again gives a key |
| `message` | is given the first verdict that applies, as every message is (foundations §2.5): `duplicate` where the first was taken, and the run has not ended and was not asked to stop. Where it has ended or was asked to stop since, the second is `run_ended`, and the record says what became of the first |
| `stop`, `label` | changes nothing more |
| `answer` | is `not_open` where the first counted, and the record says who answered. Where the first did not count, the second is judged as any answer is (§7.1) |
| `delete` | is `not_found`, since the record is gone |
| `take` | **hands out other attempts.** Those of a reply that was lost end as lost (worker §4) |
| `beat` | is answered as the attempt then stands |
| `settle` | is answered `ended`, since the attempt ended with the first (worker §4) |
| `deploy` | makes no change, and is kept as a deployment of its own (deployments §5) |
| `deliver` | starts nothing twice: each start is `duplicate` (providers §6) |
| a request at the door | as the trigger's `key` says (starts §3) |

**A request that the first check of §3 refuses was not done.** Of a request that §3 judges, the credential is judged before anything else. So where that check refuses a request, nothing of the request was done: a `start` with no `key` that was refused so made no run. A request that is made after one so refused is judged as though the refused one had not been made.

## 9. What may change

The address says the version, `/v1`, and a request carries no other. The worker's and the provider's calls carry `protocol`, which is their pages' own.

From the first release on, `/v1` changes by adding alone: a call, a member that a body may leave out, a word that a member of a body may take, a member of a reply, a reason, a rule of a finding, a name of an event in a stream, an edition, and a word of any other set in a reply that its page does not call closed (versions §2). A client reads past a member that it does not know, takes a reason that it does not know by its class, takes a finding whose rule it does not know by its `at` and its `message`, ignores an event of a stream whose name it does not know, shows an edition that it does not know and decides nothing by it, and takes any other word that it does not know as versions §2 and the set's page say. Before that release, anything of it may change. The [versions](versions.md) page says what every other version promises.

## 10. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| | Law | Held by |
|---|---|---|
| H1 | **One order.** Every request is judged in §3's order: one that would fail two checks is refused by the earlier, and what is judged later changes nothing of its reply | a suite over every route, with a request that fails each pair of checks; so far `a_request_with_several_faults_is_refused_by_the_earliest`, over a call made for the test, with a request for each of the 120 sets of two or more of seven faults: one of each of §3's first four checks, and three of its fifth, the media type, the length and that the body is an object |
| H2 | **A refusal is a problem.** Every reply whose status is not 200, but for the two that send a browser on, is a problem whose reason is one of §4's, with that reason's status and class, and with details under that reason's keys alone | the types, which make a problem from a reason alone; and a suite over every route; so far, of the types, `a_problem_writes_its_reasons_keys_alone`, over each reason of which a problem can be made; and, of the routes, `each_fault_alone_gives_its_own_refusal`, over a call made for the test and the seven faults of H1's holder |
| H3 | **Again is as §8 says.** A request that is made twice, with the first's reply lost or not, leaves what §8 says and nothing else | a suite over every call, with the first reply dropped; so far, with no reply dropped and none asked over a route, `a_start_whose_key_names_a_run_is_answered_with_that_run_and_makes_none`, of `start` with a key; `twice_is_once`, of `deploy`, that it makes no change; and `a_settle_is_answered_by_what_the_store_holds_of_its_attempt`, of `settle` |
| H4 | **A list loses nothing.** An item that is in a list from its first reply to its last, whatever is written meanwhile, comes exactly once | a suite over every list, with writes between its replies |
| H5 | **A stream closes with its credential.** Nothing is sent in a stream after the instant from which a request with its credential would be refused as expired | a suite over `follow`, with a credential of each kind that has such an instant, which comes while its stream is open |

Each context keeps the first four for its own calls, and runs keeps the fifth.

## 11. Words

These are the API's own words, and its own senses of call and refusal, which graphs and releases own ([contexts](contexts.md) §3). Every other word of this page is the one that its context's page defines, or, for the program's own words, the page of the program that states it ([contexts](contexts.md) §3).

| Word | Meaning |
|---|---|
| **route** | a method and an address that a server answers |
| **call** | here, a named request to one context, as the worker page says it of its three. A call node is the kinds page's |
| **reply** | what a server gives back for a request |
| **refusal** | a request that is not done, whose body is a **problem**. A deployment's refusal, which `plan` answers and §7.2 writes, is releases' ([deployments](deployments.md) §8) |
| **problem** | the body that answers a request that is refused |
| **reason** | the fixed name of why a request was refused |
| **class** | which of six kinds a reason is, written as `code` |
| **stream** | a reply that stays open, in which a server sends a run's updates as they are made |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| endpoint | route, or call |
| error type, of a refusal | reason. An error type is the [errors](errors.md) page's word, for a way in which work fails |
| response, of what a server gives its client | reply |
| cursor, page token | `next`, and `after` |
| event stream, live feed | a stream of updates (§6). What the format of a stream calls an event is, to a reader, the record, an update or the end |
| idempotent | what a request does when it is made again (§8) |

## Why

**Why every call is a `POST` with a body.** There is one way to say what is asked, and it is JSON. An address that held a run's id, or a filter in a second notation, would be a second way with its own rules for what may be written in it. And an address that is the same for every request of a call says the space and the permission by itself, so both are judged before a body is read.

**Why 200 alone.** A client asks one thing of a status: was it done. What was done is in the reply, under names, and a second status for "done, and something was made" says nothing that `verdict` does not.

**Why a problem, and why it holds no sentence of its own.** RFC 9457 is a form that tools already read. A sentence written for one refusal is what a client ends up parsing, and then no wording can change. So a reason's two sentences are fixed, and what varies has a key.

**Why a class beside the reason.** A client that meets a reason it does not know still has to do something. Six classes are few enough to write a branch for each, and one of them, `transient`, is the only leave to make the same request again.

**Why the credential comes first.** A request that has not said who asks is told nothing, not even that an address names no call. So the list of what a stranger can learn from a server has one line.

**Why the origin rule, and no check of the `Host` header.** A credential in the `Authorization` header is put there by code that holds it, and a page of another origin holds none. A session and the development identity are different: the browser, or the server, supplies them. Without the rule, any page that a person opens could act as that person, or as `dev` on their own machine. The alternative, to compare the `Host` header with the server's address, was rejected: it stops a page that reaches the server under another name, which the origin rule stops too, and it does not stop a page that asks by the right one.

**Why a stream.** A reader that keeps up with a run by held requests makes one request for each update, and each is judged from the start. A stream is judged once, and then carries every update that the run has. It needs three rules that a held request does not: where a reader takes up again, what keeps a quiet connection open and its events moving, and when it ends. Each has one answer here. A reader takes up at the record's number, as `read` does, so a stream has no position of its own and a broken one loses nothing. A line every 15 seconds is well inside the 60 seconds after which a common proxy closes a connection on which nothing is said, and a header of the reply tells one common proxy not to hold events back. And a stream closes after the end, which is an event that says that its run has ended, or when its credential expires.

**Why server-sent events, by a `POST`.** The format is a standard, which a browser reads, and which any client reads that takes a reply's body as it comes, over HTTP and at the address of every other call. It goes one way, which is all that is needed: what a reader asks of a run, it asks by a call. A socket would be a second protocol through every proxy, for a second direction that nothing uses. The call is a `POST` with a body, as every call is, so it is judged in §3's order, and by the origin rule as that rule stands. A browser's own reader of the format asks by `GET` alone, with no body and no header of the page's own, so a page reads the stream from the reply's body, as it reads any reply.

**Why a held request stays.** A worker's `take` is one. And a client that waits for the next change of one run reads one JSON object each time that it asks.

**Why the address alone says the version.** A client and a server that told each other their versions would need a rule for every pair. A version that only gains things needs one rule, which is §9's.

**Why graphs and rehearsals take no request.** A check that needed a server could not run where an author writes, and one more route to it would be one more way for the same document to be judged. A deployment and a plan already judge every document that a server is given.

**Why a list holds no payload.** A list of fifty runs with their inputs, or of fifty deployments with their evidence, has no bound that anyone chose. The call that reads one thing answers one thing whole.

**Why a message's id is bounded.** It stands in the names of what the run keeps of the message (machine §4), and a store's index holds no name of every length.

**Why `find` says what an approval asks.** What waits for a person is the one list that a person opens to act on. Without it, that list would cost one request for each of its lines.

**Why the reasons are served.** A problem's `type` is a reference, and one that nothing answers is a name with no meaning behind it. A client, or an agent that has only the server, reads from it everything that it may be refused with.

**Why `unavailable` promises nothing.** A server that lost its store in the middle of a request does not know whether the write was kept. Saying so, with a table of what asking again does, is all that a client can use.

**Why one bound on what is held open, and room kept beside it.** A held request and a stream each keep a connection, and a stream keeps one for as long as its run lasts. What one program may hold open is finite, and the routes of health share its listener, so a server that held without a bound would stop answering everyone at once. So it bounds what it holds open, the two together, and past the bound it refuses at once, with a time to ask again. A request that is answered at once holds only its connection, within the room of 128 that §6 keeps, and a server keeps no count of how much each client asks (bounds §4). Where it cannot serve, it says `unavailable`, whose class, `transient`, leaves a client to ask again.
