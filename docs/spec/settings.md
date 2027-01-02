# Settings

What a server is told when it starts: its mode, where it listens and where it is reached, where its store is, how many requests it holds open, which runner carries its runs, whom it believes, how long it keeps a record, where it finds a secret's value, and, in development, the script that answers for its agents' models. This page builds on [principals](principals.md), which says what an identity provider and a listed credential are; on the [API](api.md), which says what the server's own address is for; on the [record](record.md); and on the [Temporal runner](temporal.md). It uses their words and those of the [foundations](foundations.md). Its reader is whoever runs a server.

## 1. How a start reads them

A server reads its settings once, as it starts. Each *setting* has a name, and its value is read in five *layers*, each over the one before:

1. its default;
2. its mode's own, where production's differs;
3. the file that the option `--config` names, written in TOML;
4. its variable;
5. its option, in the invocation ([command line](cli.md) §5).

**The file is read strictly.** A key that no setting names is refused, and so is a value that its setting does not take. Each of its keys is read so, whatever a later layer says over it. A variable whose option is given is not read, as the command line page says of every variable (§1, §6 and §9 there), so what it holds refuses nothing. The level of the program's log is no setting: it is the command line's variable `KINEGRAPH_LOG` (§1 there).

**A list and a table are written in the file alone.** They have no variable and no option.

**A path that is not absolute is read from the folder in which the program was started,** as the system resolves it, whichever layer gave it. So the default `.kinegraph/dev.db` is in that folder, but for `dev`, which keeps it in the project's folder ([project](project.md) §5).

**No setting holds a secret.** A password, a client's secret and a key are each named by the file that holds it. The server reads that file each time it needs what the file holds, so a secret that is changed there needs no new start. The one apart is the API key that proves the server to Temporal (`runner.temporal.api_key_file`): the server reads its file at each try to connect to Temporal, and once it has reached Temporal it sends the key that it read then with each request until it ends, so a key that is changed there after that is taken at the server's next start. A listed credential is listed by its SHA-256 (principals §2.3). So a server's settings can be shown whole.

`kinegraph config check` reads and checks the settings as a start does, and starts no server. `kinegraph config show` gives each setting's value and the layer that it came from. Each answers with one line, as every leaf that does not stay does ([command line](cli.md) §1).

## 2. The settings

A cell that says *none* means that the setting has no value until one is given. An empty cell under "In production" means that production's default is the default.

| Setting | Takes | Default | In production | Variable | Option | What it says |
|---|---|---|---|---|---|---|
| `mode` | `development` or `production` | `development` | | `KINEGRAPH_MODE` | `--mode` | How the server runs. In `development` it listens on this machine alone and gives the development identity (principals §2.4). In `production` it believes the credentials that its settings name, and no other |
| `listen` | an IP address and a port, as `127.0.0.1:5463` or `[::1]:5463` | `127.0.0.1:5463` | `0.0.0.0:5463` | `KINEGRAPH_LISTEN` | `--listen` | Where the server listens |
| `address` | `https://` or `http://`, a host, and a port where it is not the scheme's own, with nothing after it | none | | `KINEGRAPH_ADDRESS` | | The server's own address (API §3): where a person's browser reaches it |
| `held` | an integer of 1 or more | `500` | | `KINEGRAPH_HELD` | | How many requests the server holds open at one time, held requests and streams together (API §6) |
| `store.kind` | `memory`, `sqlite` or `postgres` | `sqlite` | none | `KINEGRAPH_STORE_KIND` | | Where the store is kept: in memory, and lost when the server stops; in the SQLite file that `store.data` names; or in the Postgres database that `store.url` names |
| `store.data` | a path | `.kinegraph/dev.db` | none | `KINEGRAPH_STORE_DATA` | | The file of a `sqlite` store. Whatever makes the store makes the file where it is missing, with the folders above it ([versions](versions.md) §3) |
| `store.url` | `postgresql://<user>@<host>:<port>/<database>` | none | | `KINEGRAPH_STORE_URL` | | The database of a `postgres` store. It holds no password. Each of its names is written as it is, and holds no `%`. Its user and its database are each of 1 to 63 bytes. The store verifies the database's certificate and its name. Its query may say `sslmode=disable`, which turns that off, and nothing else |
| `store.ca` | a path | none | | `KINEGRAPH_STORE_CA` | | A file of certificates, in PEM, against which the database's certificate is verified, in place of the system's own |
| `store.password_file` | a path | none | | `KINEGRAPH_STORE_PASSWORD_FILE` | | The file that holds the password of the user that `store.url` names |
| `store.schema` | a text of 1 to 63 bytes, which holds no U+0000 | `kinegraph` | | `KINEGRAPH_STORE_SCHEMA` | | The schema of the database in which the store's tables are. Two servers with two schemas keep two stores in one database |
| `store.pool` | an integer from 1 to 64 | `8` | | `KINEGRAPH_STORE_POOL` | | How many connections to the database the server holds |
| `store.timeout` | an integer from 1 to 300 | `10` | | `KINEGRAPH_STORE_TIMEOUT` | | The most seconds that one call to the database may take, its wait for a connection among them, before the request that asked for it is `unavailable`; a request may make several (API §4) |
| `runner.kind` | `local` or `temporal` | `local` | | `KINEGRAPH_RUNNER_KIND` | | Which runner carries the server's runs: the [local runner](local.md), on this one server, or the [Temporal runner](temporal.md) |
| `runner.temporal.address` | a host and a port, as `127.0.0.1:7233` | none | | `KINEGRAPH_RUNNER_TEMPORAL_ADDRESS` | | Where Temporal is reached |
| `runner.temporal.namespace` | a text | `default` | | `KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE` | | The Temporal namespace that the server works in (Temporal runner §1) |
| `runner.temporal.tls` | `true` or `false` | `false` | `true` | `KINEGRAPH_RUNNER_TEMPORAL_TLS` | | Whether the server speaks TLS to Temporal, and verifies its certificate and its name |
| `runner.temporal.ca` | a path | none | | `KINEGRAPH_RUNNER_TEMPORAL_CA` | | A file of certificates, in PEM, against which Temporal's certificate is verified, in place of the system's own |
| `runner.temporal.api_key_file` | a path | none | | `KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE` | | The file that holds the API key that proves the server to Temporal: one line of text, read at each try to connect to Temporal (§1), which the server sends with each request. A server with none presents nothing. No certificate of the server's own is presented |
| `runner.temporal.queue` | a text | `kinegraph` | | `KINEGRAPH_RUNNER_TEMPORAL_QUEUE` | | The server's queue (Temporal runner §2) |
| `runner.temporal.worker_deployment` | a text | the server's queue's name | | `KINEGRAPH_RUNNER_TEMPORAL_WORKER_DEPLOYMENT` | | The worker deployment that the server's workers of Temporal's tell Temporal (Temporal runner §7) |
| `runner.temporal.build` | a text | the program's version | | `KINEGRAPH_RUNNER_TEMPORAL_BUILD` | | The build that the server's workers of Temporal's tell Temporal (Temporal runner §7, versions §4) |
| `runner.temporal.queues` | a table from a namespace of kinds (document §2) to a queue's name | empty | | | | The queue of each namespace's jobs (Temporal runner §5). `{space}` in a name stands for the job's space. A namespace that the table leaves out has the queue of its own name |
| `access.identity_providers` | a list of at most eight tables (§3) | empty | | | | The identity providers that the server trusts (principals §2.1), and which of them is the one for people (principals §2.2) |
| `access.credentials` | a list of tables (§3) | empty | | | | The listed credentials (principals §2.3) |
| `record.keep_days` | an integer of 1 or more | `90` | | `KINEGRAPH_RECORD_KEEP_DAYS` | | How many days the record of a run that has ended is kept (record §5) |
| `record.keep_days_by_space` | a table from a space's name to an integer of 1 or more | empty | | | | The same for one space, in place of `record.keep_days` |
| `secrets` | a path | none | | `KINEGRAPH_SECRETS` | | The folder under which the server finds a secret's value, as a worker's library does ([worker](worker.md) §2): for the work that it does itself ([local runner](local.md) §4, Temporal runner §5) and for the door ([starts](starts.md) §4.2). A server with none finds no secret's value |
| `agent.script` | a path | none | | `KINEGRAPH_AGENT_SCRIPT` | | The script that stands where the model's service is, for the agent nodes whose ids it holds ([agent](agent.md) §3). The server reads it as it starts |

**A `postgres` store rests on its database keeping what it has answered as committed,** which Postgres does as it is installed: `fsync` is `on`, and `synchronous_commit` is anything but `off`. The server sets neither, and does not look. Where `synchronous_commit` is `off`, a crash of the database can lose what the server answered last, such as a start that it answered as started, or a settlement that it accepted, whose work may then be done again; and each step is there whole or not at all. Where `fsync` is `off`, a crash of the machine that the database is on can damage the store itself.

**After an outage of its database, a server whose runner is local is to be started again.** A start that the database kept as its answer was lost was answered `unavailable`, and its run waits for a server's next start (local runner §2).

**A pooler in front of the database hands on what a connection asks.** Every connection of the server's reads only, unless a `BEGIN` says that it writes: it asks for that as it is made, by `-c default_transaction_read_only=on` in the startup parameter `options`. Where the pooler refuses the ask, no connection is made. Where it drops it, the server goes on without that guard, and a write whose `BEGIN` the database refused may be kept in part.

**The database's encoding is UTF-8.** The server does not look at that either. A text that a database of another encoding does not take is refused as it is written: nothing of what was asked is kept, and the request is `unavailable` (API §4).

## 3. Whom a server believes

**An identity provider** is one table of `access.identity_providers`. The principals page says what each of its keys means (§2.1, §2.2). This is how each is written:

| Key | Takes |
|---|---|
| `issuer`, `keys`, `audience`, `prefix` | a text each |
| `name` | a claim's name. Left out, it is `sub` |
| `required` | a table from a claim's name, which is not empty, to the value that the claim must have: a text, a number, or `true` or `false` |
| `space` | a space's name; or `"*"`, which is every space; or a table with the one key `claim`, the name of the claim that holds the space |
| `role` | one of the four roles; or a table with `claim`, a claim's name, and `gives`, a list of tables that each hold a `value` and a `role`, read in their order. A `value` is a text, a number, or `true` or `false`, and where the claim holds a list, it is looked for among the list's items |
| `people` | `true`, on the one for people. Left out, it is `false` |
| `client_secret_file` | a path, on the one for people alone: the file that holds the client's secret, where the identity provider asks for one |
| `scopes` | a list of texts, on the one for people alone: the scopes to ask for beside `openid` |

**A listed credential** is one table of `access.credentials`, with four keys: `name`, which is written as a space's name is (principals §1); `role`, one of the four roles; `space`, a space's name, or `"*"` for every space; and `sha256`, the SHA-256 of the credential as it is presented, in 64 lower-case hexadecimal digits.

## 4. What a start refuses

A server does not start where its settings do not pass. The strict reading refuses what §1 says, and the principals page says what a start refuses of the identity providers and the listed credentials (§6). Beside those, a start refuses:

1. a server in `development` whose `listen` names another IP address than `127.0.0.1` and `::1`;
2. a server in `production` that gives no `store.kind`, whose store is in `memory`, or whose `store.url` says `sslmode=disable`;
3. a `sqlite` store with no `store.data`, a `postgres` store with no `store.url`, and a setting of the store that is given for a kind that `store.kind` does not say: `store.data` for any but `sqlite`, and each of the others for any but `postgres`;
4. the `temporal` runner with no `runner.temporal.address`, a setting under `runner.temporal` that is given where the runner is `local`, and a `runner.temporal.ca` or a `runner.temporal.api_key_file` where `runner.temporal.tls` is `false`;
5. a key of `runner.temporal.queues` that is no namespace, and a queue's name that holds `{` or `}` other than in `{space}`;
6. a `client_secret_file` or `scopes` on an identity provider that is not the one for people;
7. a key of `record.keep_days_by_space` that is no space's name (principals §1);
8. a `secrets` that names what is no folder, and a file that a setting names and that the server cannot read, but for the file of a `sqlite` store where it is missing, which whatever makes the store makes (`store.data`);
9. a server in `production` that is given `agent.script`, and a file of that setting that holds no script (agent §3);
10. a `held`, given or by default, that with the 128 connections of API §6 is more than the files that the system lets the server open, once the server has raised its own limit of open files as far as the system lets it.

A setting is *given* where a file, a variable or an option says it. A default refuses nothing by being there, but for `held`'s (10). That check counts the connections alone: the files that the server opens for itself, its store's among them, stand beside them, and a start does not count those.

Each refusal names the setting, the layer that its value came from, which is one of `default`, `mode`, `file`, `variable` and `option`, and the change that it needs. A start says every refusal that it finds, and not the first alone.

## 5. A file

A server in production, on Temporal and Postgres, that believes one identity provider and one listed credential:

```toml
mode = "production"
address = "https://kinegraph.example.com"
secrets = "/run/secrets/spaces"

[store]
kind = "postgres"
url = "postgresql://kinegraph@db.example.com:5432/kinegraph"
ca = "/etc/kinegraph/db-ca.pem"
password_file = "/run/secrets/kinegraph/db-password"

[runner]
kind = "temporal"

[runner.temporal]
address = "temporal.example.com:7233"
namespace = "workflows"
api_key_file = "/run/secrets/kinegraph/temporal-key"

[runner.temporal.queues]
shop = "shop-{space}"

[[access.identity_providers]]
issuer = "https://id.example.com"
keys = "https://id.example.com/keys"
audience = "kinegraph"
prefix = "staff"
people = true
client_secret_file = "/run/secrets/kinegraph/client-secret"
space = "*"
role = { claim = "groups", gives = [{ value = "platform", role = "admin" }, { value = "support", role = "operator" }] }

[[access.credentials]]
name = "shop-worker"
role = "worker"
space = "shop"
sha256 = "<the SHA-256 of the credential, in 64 lower-case hexadecimal digits>"

[record]
keep_days = 30
```

A server that is started with no file, no variable and no option is in `development`: it listens on `127.0.0.1:5463`, keeps a SQLite store in `.kinegraph/dev.db`, carries its runs with the local runner, and gives the development identity to each request that presents no credential.

## 6. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| # | Law | Held by |
|---|---|---|
| C1 | **A check and a start agree.** What `config check` passes, a start takes. What it refuses, a start refuses, with the same refusals | the settings' suite, which gives each of its files to both |
| C2 | **No setting holds a secret.** What `config show` gives proves no one to anything | the settings' suite, which names files that hold planted secrets and looks for each secret in what `config show` gives |

## 7. Words

| Word | Meaning |
|---|---|
| **setting** | one thing that a server is told when it starts, under a name |
| **layer** | one of the five places that a setting's value comes from |
| **mode** | `development` or `production`: whom a server believes, and where it may listen |
| **given**, of a setting | said by a file, a variable or an option, and not by a default alone |
| **store** | where a server keeps what it keeps: in memory, in a SQLite file, or in a Postgres database, as `store.kind` says |
| **host's name**, in `address` and in `runner.temporal.address` | labels joined by dots, 253 characters at most in all, with no dot at its end. A label is 1 to 63 characters, each a letter or a digit of ASCII or `-`, and neither opens nor ends with `-` |
| **host and port**, of `runner.temporal.address` | a host's name, an IPv4 address of four decimal parts, each from 0 to 255 with no leading zero, or an IPv6 address in brackets with no zone; a colon; and a port from 1 to 65535 in digits with no leading zero. A host's name whose last label is digits alone, or `0x` or `0X` followed by hexadecimal digits alone or by nothing, is taken only where it is such an IPv4 address, since a URL reads it as one |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| configuration, of a server | its settings. A *configuration* is what a node gives its kind (document), and `config` is the name of an option and of two leaves |
| flag | option |
| environment variable | variable |

## Why

**Why a file that is read strictly.** A key that is misspelt and passed over leaves a server on a default that nobody chose, and nothing says so until the default does harm. A refusal at the start costs one look at one line.

**Why no setting holds a secret.** A value in a variable or among an invocation's words is read by whatever lists a machine's programs, and a value in the settings file is read by everyone who may see how a server is set. A file of its own can be handed to the server alone, and a change of it is taken with no new start, but for the one that §1 sets apart. And settings with no secret in them can be shown, compared and kept in a repository.

**Why a list is written in the file alone.** A list in a variable needs a second notation, with its own rules for what may be written in it, for something that is written once.

**Why development listens on this machine alone.** The development identity has every permission in every space, and a server gives it to whoever asks without a credential. On an address that another machine reaches, that is everyone.

**Why production states its store.** A server that chose where its store is has a store that the person who runs it did not put there, and may not find again.

**Why production takes no script.** A scripted reply is what its author wrote, and no model's work, and a run's record does not mark it. So a server that people rely on starts with none.

**Why a queue's name may hold the space.** Nothing creates a space (principals §1), so no setting could list them. One line with `{space}` gives every space a queue of its own, the ones that come later too.

**Why a default refuses nothing, but for `held`'s.** A person who changes the store's kind did not write the other kind's defaults, and should not have to unsay them. Whether `held`'s default can be held is the system's to say and not the person's, so a start judges it where it runs.
