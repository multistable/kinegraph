# The pack that kinegraph carries

Three kinds whose work is outside the engine: a request to an address, a payload sent to an address, and a question to a model. Each is an effect as an author's own is. Its work is done in attempts by a worker ([worker](worker.md)), it has a manifest ([manifest](manifest.md)), and its firing emits on `main`, or fails as that of any node that settles once does (foundations §2.3). They are kinegraph's own in two ways alone: a document names them with no namespace, at version `1`, and the check carries their manifests, so no lock file holds them. A fourth kind is kinegraph's own in the same ways, a process whose turns ask the model that `llm` asks, and the [agent](agent.md) page states it. This page builds on those two pages, on [the document](document.md), on [the machine](machine.md) and on [starts](starts.md), and uses their words.

## 1. The three

| Kind | What a node of it does | What `main` gives |
|---|---|---|
| `http_request` | sends one request to an address and reads the reply | the reply's status and body, whether the body was cut, and how long the reply took |
| `webhook` | sends a payload to an address | the reply's status, and how long the reply took |
| `llm` | asks a model one question | the reply, as text or as a value of a schema, and what the question used |

Each takes `retry` and `timeout_seconds`, as every effect does (document §2). The manifests of `http_request` and `webhook` state `"timeout_seconds": 30`, and none of the three states `retry`, so the document page's values hold.

**One attempt, one sending.** An attempt sends its request once, or asks its question once. Nothing is tried again inside an attempt. Whether the work is tried again is the machine's to decide (machine §5.3), from what the failure says: `retryable`, and `retry_after_seconds` where what answered said how long to wait (worker §3).

**One limit of time.** The worker gives a request until the attempt's deadline (worker §4) and no longer. At the deadline the worker abandons the request and settles nothing: the engine ends the attempt as `attempt.timed_out`, as it ends any attempt (worker §4). No field of these kinds states another limit.

**A secret is read where it is used.** A bearer's token, a signing secret and the key for a model each take a secret alone (manifest §2), so each is written as the read of a secret, alone at its position (document §4). So the worker's library fills it, the machine never has it (L17), and what the node gives back is withheld (worker §2).

## 2. Where a request may go

`http_request` and `webhook` send to the address that `url` gives once the node's reads are resolved. Before a request is sent, the worker checks the url:

1. Its scheme is `http` or `https`, it has a host, and it holds no user information. It may name a port. A fragment is not sent.
2. Where the host is written as an address, the address is public. Where it is a name, every address that the name resolves to is public.

An address is judged in two steps, in this order. First, an IPv6 address in the mapped form (`::ffff:0:0/96`) or under the translation prefix (`64:ff9b::/96`) is taken as the IPv4 address that it carries, and that address is the one judged. Then the address is *public* where it is not multicast, and the registries of special-purpose addresses that RFC 6890 sets up, as they stand when the worker is built, either do not hold it or hold it as globally reachable. An entry that says anything else of reachability, as one that calls the question not applicable, makes its addresses not public. So no loopback, private, link-local, shared or unspecified address is public, and no reserved one.

A url that does not pass fails the attempt with `http.blocked_url`, and no further attempt is made. A name that resolves to no address fails as a connection that was not made does (§3), and may be tried again.

The request is sent to one of the addresses that were checked, directly and through no proxy, and to no other, so a name that resolves otherwise a moment later changes nothing. A redirect is not followed: a reply whose status is in the 300s is a reply like any other, judged by its status.

## 3. `http_request`

| Field | What it holds | Where left out | Takes |
|---|---|---|---|
| `url` | the address, as text | required | a template |
| `method` | `GET`, `POST`, `PUT`, `PATCH` or `DELETE` | `GET` | a literal |
| `headers` | an object whose values are text | no header of the node's | a template |
| `query_params` | an object whose values are text, numbers or booleans. Each is added to the url's query: text as it is, a number and a boolean as JSON writes them | none | a template |
| `body` | an object, sent as JSON | no body | an expression |
| `auth` | the proof that the request carries (§5) | none | as §5 says |
| `fail_on_status` | whether a reply outside the 200s is a failure | `true` | a literal |

**What is sent.** The node's headers; then the headers of the proof, each in the stead of a header of the same name; then two that the worker adds where the node wrote none of that name. `Content-Type: application/json` is added where a body is sent. `Idempotency-Key` is added where the method is not `GET`. It holds the SHA-256 of the job's key (machine §4) as UTF-8, in lower-case hexadecimal, since a key may hold characters that a header may not. It is the same at every attempt, so a receiver that keeps it does the work once.

**What `main` gives.**

| Key | What it holds |
|---|---|
| `status_code` | the reply's status |
| `body` | the reply's body. Its type is `unknown` |
| `truncated` | whether the body was longer than was read |
| `duration_ms` | from the sending to the last byte read, in milliseconds |

At most 524,288 bytes of a body are read. `body` is null where the reply has none. It is a value where the reply names a media type of JSON, the body was not cut, and the body is JSON. Otherwise it is text: the bytes read as UTF-8, with the mark of replacement at each that is not.

**How the reply is judged**, where `fail_on_status` is `true`:

| The reply | What follows |
|---|---|
| a status in the 200s | `main` |
| status 429 | a failure with the error type `http.rate_limited`, retryable. It says to wait what the reply's `Retry-After` says, where that is a number of seconds written in digits alone, and 30 seconds otherwise |
| status 408, or one in the 500s | a failure with the error type `http.unavailable`, retryable |
| any other status | a failure with the error type `http.status`, not retryable. Its `details` hold `status_code` and `body_excerpt`, the first 500 bytes of the body, read as text as `body` is |
| none: no connection was made, or it broke | a failure with the error type `http.unreachable`, retryable |

Where `fail_on_status` is `false`, every reply goes to `main`, whatever its status, and only the last row fails.

## 4. `webhook`

| Field | What it holds | Where left out | Takes |
|---|---|---|---|
| `url` | the address, as text | required | a template |
| `method` | `POST`, `PUT` or `PATCH` | `POST` | a literal |
| `headers` | an object whose values are text | no header of the node's | a template |
| `payload` | an object, sent as JSON. It is the whole body: nothing wraps it | an empty object | an expression |
| `auth` | the proof that the request carries (§5) | none | as §5 says |

What is sent is as §3 says, and both of the worker's headers are added, since there is always a body and the method is never `GET`.

`main` gives `status_code` and `duration_ms`, as §3 does, and nothing of the reply's body. The reply is judged as §3's table judges it, so its failures are `http.rate_limited`, `http.unavailable` and `http.unreachable` as there, with one row changed: any status that is not in the 200s, 408, 429 or in the 500s is a failure with the error type `webhook.rejected`, not retryable, with the same `details`.

## 5. The proof that a request carries

`auth` is an object with exactly one of two keys, as a trigger's is at the door, and what it adds to a request is what the door's steps check (starts §4.2). It differs in one thing: here the secret is the read of a secret and not its name, because a worker sends the request (§1).

**`bearer`** holds `token`, the read of a secret. It adds the header `Authorization`, with the word `Bearer`, a space and the secret's value.

**`hmac`** holds `secret`, the read of a secret, and five fields with the meanings and the values where left out that the starts page gives them: `algorithm`, `header_name`, `signature_format`, `signed_payload_format` and `timestamp_header`. It has no tolerance, since it checks nothing. `token` and `secret` each take a secret alone, and each of the five other fields takes a literal (manifest §2).

- *The instant of signing* is the worker's clock at the sending, in whole seconds.
- *The signed bytes* are made as the door makes them, from the body exactly as it is sent, and from no bytes where there is no body.
- *The signature* is the HMAC of the signed bytes, with the algorithm, under the secret's value as UTF-8: in lower-case hexadecimal with `hex` and `github_v1`, and in padded base64 with `base64`.
- The header that `header_name` names holds the signature alone, with `hex` and `base64`. With `github_v1` it holds the algorithm's name, `=` and the signature, as in `sha256=…`. With `github_v1` and `stripe_v1` together it holds `t=`, the instant, `,v1=` and the signature.
- Where `timestamp_header` is set, that header holds the instant.

## 6. `llm`

A node of this kind asks one question of a model through Anthropic's Messages API.

| Field | What it holds | Where left out | Takes |
|---|---|---|---|
| `model` | the model's name, as its service writes it | required | a literal |
| `api_key` | the key for the model's service: the read of a secret | required | a secret alone |
| `prompt` | what is asked, of at least one character once its reads are resolved | required | a template |
| `system_prompt` | what the model is told before the question | none | a template |
| `max_tokens` | the most that the reply may hold, from 1 to 64,000 | 1,024 | a literal |
| `temperature` | from 0 to 1 | 0 | a literal |
| `output_schema` | the schema of an object, which the reply must then be | the reply is text | a schema, and no expression |

**What `main` gives.**

| Key | What it holds |
|---|---|
| `text` | the reply's text, and null where `output_schema` is stated |
| `data` | the reply as a value, of the type that `output_schema` states (manifest §3), and null where none is stated |
| `model` | the name of the model that answered |
| `usage` | an object of two whole numbers, `input_tokens` and `output_tokens` |

Where `output_schema` is stated, the model is made to answer with one value of that schema, and the worker validates the value against it (types §2.5). A reply that holds no such value, or one that does not pass, is a failure with the error type `llm.schema_mismatch`, retryable; the failure's `details` are the violation ([errors](errors.md) §1), which says `missing` of the whole value where the reply holds none. Where none is stated, a reply that holds no text is a failure with the error type `llm.empty_response`, retryable.

**How the service's reply is judged:**

| The service answers | What follows |
|---|---|
| status 200 | `main` where the reply holds what was asked. Where it does not, `llm.schema_mismatch` or `llm.empty_response`, as the paragraph on `output_schema` says |
| status 429 | a failure with the error type `llm.rate_limited`, retryable. It says to wait what the service says, and 30 seconds where it says nothing |
| status 401 or 403 | a failure with the error type `llm.auth_error`, not retryable |
| status 400, 404 or 422 | a failure with the error type `llm.bad_request`, not retryable |
| any other status in the 400s | a failure with the error type `llm.api_error`, not retryable |
| any other status, or no reply | a failure with the error type `llm.unavailable`, retryable |

Each failure that is not retryable holds the status in its `details`, as `status_code`.

An attempt that is made again asks again, and the service counts the question again. Nothing here makes a question safe to repeat.

## 7. What the check refuses

The manifests of the three refuse most of what can be written wrongly, as any manifest does (manifest §2). Beside that, the check refuses a node of these kinds in which:

1. `url` is a literal whose scheme is neither `http` nor `https`, or that holds user information;
2. `auth` holds anything but exactly one of `bearer` and `hmac`;
3. `signed_payload_format` is `slack_v0` and `timestamp_header` is left out;
4. `signed_payload_format` is `stripe_v1` and `signature_format` is not `github_v1`: no receiver could find the instant of signing;
5. `output_schema` is not the schema of an object.

The fourth is refused of a trigger at the door too (starts §5).

The check refuses the same of a node's item that names one of the three (manifest §3).

## 8. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| | Law | Held by |
|---|---|---|
| P1 | **A request goes where it was checked.** No request of these kinds reaches an address that is not public: not by a name that resolves to one, not by a name that resolves otherwise when the request is sent, and not by a redirect | cases over the worker, with a resolver and a receiver that each case holds |
| P2 | **What is signed here passes the door.** A request that a node signs with `hmac` passes the door's steps (starts §4.2) for the same fields and the same secret, while its instant of signing is within the tolerance | a property over the two, for every pair of formats that the check takes |
| P3 | **One attempt, one sending.** An attempt of these kinds sends at most one request | cases that count the requests at a receiver that each case holds |

## 9. Words

These add to the words of the pages that this one builds on.

| Word | Meaning |
|---|---|
| **public**, of an address | one that is not multicast, and that the registries of special-purpose addresses do not hold or hold as globally reachable (§2) |
| **token**, of a bearer | what `bearer` holds, the read of a secret whose value a request carries after the word `Bearer`, as HTTP names it (§5) |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| SSRF | a request to an address that is not public |
| allow-list, deny-list | the addresses that are public |
| LLM, in prose | a model |
| provider, of a model | the model's service |
| backoff | the wait before the next attempt |

## Why

**Why an attempt sends once.** Where a worker and the machine each decide to try again, the tries multiply: a node that asks for three attempts, in a worker that sends three times for each, makes nine requests where the document says three, and the wait between them is nobody's to state. The machine decides, from what the failure says, and the document says how often.

**Why there is one limit of time.** A request's own limit under an attempt's limit is two numbers for one question, how long this work may take, and the smaller always wins.

**Why only a public address, and why the request goes to the address that was checked.** A worker runs inside someone's network, and a document's author chooses the url. An address inside that network, or the one at which a machine reads its own credentials, is not for a document to reach. A check of the name alone would not hold: the name can resolve to a public address when it is checked and to another when the request is sent. A proxy would resolve the name by itself, so the request goes through none. User information in a url would be a credential written in a document, which `auth` exists to keep out of one.

**Why a redirect is not followed.** It would send the request, with its proof, to an address that the document never named and nobody checked.

**Why `model` has no value where it is left out.** A value there names a model that its service will one day withdraw, and every document that left the field out would change what it asks on the day the value changes. A document that names its model keeps meaning it.

**Why the key for the model is read in the configuration.** A key that the worker held by itself would be one that withholding knows nothing of, and one that every node of the worker shares. Read as a secret, it is a name in the document, a value in the worker alone, and withheld from what the node gives back.

**Why `webhook` stands beside `http_request`.** It says less and gives less: a payload, an address, and whether the receiver took it. A node that only tells another system something reads as that, and nothing of the receiver's reply enters the run.
