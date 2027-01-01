# Principals and what they may do

Who is asking, how a server knows, in which space, and what they may do there. This page is [access](access.md)'s contract. Where another page says that something is access's to say, this page says it: who may take jobs ([worker](worker.md) §5), who may deploy ([deployments](deployments.md) §2), who may label a run ([starts](starts.md) §1), and who may hand in a provider's events ([providers](providers.md) §6). It uses access's words. The door for a request from outside asks nothing of this page: a trigger proves its own sender (starts §4.2).

## 1. A space

A space is named by groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most.

**Nothing creates a space.** A space is there for every principal that has a role in it (§3), and it holds what was deployed and started in it. One in which nothing was ever deployed is read as empty. So a server keeps no list of spaces that could differ from what its identity providers say, and has no act that makes or removes one.

Everything that kinegraph keeps belongs to exactly one space, and a name is unique within its space alone. No request reads or changes more than one space.

## 2. A credential

A request presents its credential in the `Authorization` header: the word `Bearer`, a space, and the credential, which is 8 KiB at most. A person at the server's own pages presents a session instead (§2.2). Where a request presents both, the header's credential is checked and the session is not read.

A server takes credentials of the kinds that its settings name, and of no other. A credential longer than 8 KiB fails the check `form` (§2.1) before anything else of it is read. One that has a listed credential's form (§2.3) is looked up among the listed, and every other is checked as a signed credential.

### 2.1 A signed credential

A *signed credential* is a JSON Web Signature (RFC 7515), in its compact form, that an identity provider made with the algorithm `RS256` or `ES256`. The settings name each identity provider that the server trusts, eight at most:

| The settings say | What it is |
|---|---|
| `issuer` | the text that the credential's `iss` must equal |
| `keys` | the address of the identity provider's set of keys. It is read from the settings alone, and never from a credential |
| `audience` | the text that the credential's `aud` must hold |
| `prefix` | what the name of each of its principals begins with: a lower-case letter, and then lower-case letters, digits and `-`, 32 characters at most |
| `name` | the claim that names the principal, which is `sub` where the settings name none |
| `required` | claims that must be there with exactly the values given, for an identity provider whose credentials say more than who: a repository, a branch, an environment |
| `space` | the space that its credentials are for: one name, or the name of the claim that holds it, or every space |
| `role` | the role that its credentials give (§3): one role, or the name of a claim and the role that each of its values gives |

The server reads an identity provider's keys when a credential first needs one, and keeps them. It reads them again for a credential that needs one once they are 5 minutes old, and for one whose `kid` they do not hold, and never twice within a minute. While they cannot be read again, those that it keeps count for an hour from when they were read. After that, and where none was ever read, a credential of that identity provider is refused as `keys_unavailable`. A read takes 5 seconds and 64 KiB at most, and follows no redirect. Of what it finds, a key counts that names a `kid`, is for signing or says nothing of its use, and is an RSA key of 2048 to 8192 bits, or a key on the curve P-256.

A signed credential is checked in this order, and refused at the first check that fails:

| | Check | It fails where |
|---|---|---|
| 1 | `form` | the credential is not a compact JSON Web Signature, or is longer than 8 KiB |
| 2 | `algorithm` | its header names another algorithm than the two |
| 3 | `issuer` | no identity provider of the settings has its `iss` |
| 4 | `key` | that identity provider's keys hold none with its `kid` |
| 5 | `signature` | the key does not prove it |
| 6 | `audience` | its `aud` does not hold the identity provider's audience |
| 7 | `expired`, `early`, `issued` | the server's clock is past its `exp`, short of its `nbf`, or short of its `iat`, each by more than 30 seconds. One with no `exp` fails `expired`, and one with no `iat` fails `issued`. `nbf` is checked where the credential has it |
| 8 | `claims` | a required claim is missing or has another value, or the claim that names the principal is missing, is empty or holds U+0000 |
| 9 | `space` | the claim that holds its space is missing, or is not a space's name (§1) |
| 10 | `role` | the claim that gives its role is missing, or none of its values gives one |

What a credential writes in another form than its check reads fails that check. A header that names a parameter twice, or that holds `crit`, fails `form`. A credential with no `kid` fails `key`, and no keys are read for it. A payload that is no JSON object, or that writes `iss` twice, fails `issuer`. A claim that is there twice, or is of another kind than its check reads, fails that check; and each of `exp`, `nbf` and `iat` is a number of seconds from the first of 1970 whose instant is in the years 0 to 9999.

The principal's name is the identity provider's prefix, a colon, and the text of the claim that names it. Where the role comes from a claim with more than one value, the first value that the settings give a role for, in the settings' own order, counts.

### 2.2 A session

A *session* is what a person has after signing in. The settings may mark one of the identity providers of §2.1 as the one for people. Of that one they say also the client that kinegraph is to it, which is its `audience`; the client's secret, where the identity provider asks for one, by the file that holds it; and the OpenID Connect scopes to ask for beside `openid`. A person signs in there by OpenID Connect's authorization code flow with a proof key (RFC 7636), and kinegraph keeps no password.

The session is the ID token that the identity provider gives for the person. The server puts it in a cookie that no script can read, and that a browser sends over TLS alone and to the server's own pages alone. It is checked at each request, as §2.1 says. So a session ends when that credential does or when the person signs out, and a server keeps none.

A request that presents a session is refused as `foreign_origin` where it has no `Origin` header, or one that is not the server's own address. The [API](api.md) page states the rule, and what that address is (§3).

### 2.3 A listed credential

A *listed credential* is for a principal that no identity provider names: a worker, say, of a server that has none, or that has one for people alone. It is 32 random bytes or more, written in base64url with no padding (RFC 4648): 43 characters or more of letters, digits, `-` and `_`. So it holds no dot, and no signed credential is written as one.

The settings list each by a name, a role, a space or every space, and the SHA-256 of the credential as it is presented. A credential that is written so is looked up by its SHA-256, and is refused, at the check `listed`, where the settings list none with it. The principal's name is the word `listed`, a colon, and the name.

### 2.4 The development identity

The *development identity* is one principal, `dev`, which a server in development mode gives every request that presents no credential. It is the one principal with every permission, in every space. A request that would be given it, and that has an `Origin` header which is not the server's own address, is refused as `foreign_origin` (API §3): a page in a browser cannot act as `dev`, and a client outside a browser, such as the [command line](cli.md), can. A server in production mode has none.

### 2.5 A request without a good credential

| Refused as | Where |
|---|---|
| `unauthenticated` | the request is to present a credential and presents none |
| `credential_refused` | its credential fails a check. The refusal names the check, and says nothing of what was expected nor of what the credential holds |
| `keys_unavailable` | the server cannot read the identity provider's keys. The credential may be good, and the same request may be made again |

## 3. Roles and permissions

There are four roles and eleven permissions. A credential gives at most one role in a space.

| Permission | Lets a principal | viewer | operator | admin | worker |
|---|---|:-:|:-:|:-:|:-:|
| `read` | read what the space keeps: workflows, revisions, deployments, runs and their records, deliveries, subscriptions, the workers that were seen, and acts (§5) | yes | yes | yes | |
| `plan` | ask what a deployment would change (deployments §6) | yes | yes | yes | |
| `start` | start a run by a workflow's name (starts §1) | | yes | yes | |
| `message` | send a message to a run (foundations §2.5) | | yes | yes | |
| `stop` | ask a run to stop | | yes | yes | |
| `answer` | answer an approval or a held firing | | yes | yes | |
| `label` | put a label on a run (starts §1) | | yes | yes | |
| `deploy` | make a deployment (deployments §2) | | | yes | |
| `delete` | delete the record of a run that has ended | | | yes | |
| `work` | take jobs, beat and settle (worker §3) | | | | yes |
| `hand_in` | hand in a provider's events (providers §6) | | | | yes |

A viewer watches. An operator also acts on runs. An admin also changes what is live. A worker does a space's work, a provider's among it, and reads nothing: what a job carries is all that it is shown.

A request that asks who its principal is needs no permission. It is answered with the principal's name and its role in each space that its credential is for. A credential for every space is answered with its role and the names of the spaces in which something was deployed. The development identity is answered as a credential for every space is, with `dev` in the role's place (§2.4).

## 4. How a request is judged

Before anything else of a request is read, it is judged in this order:

1. **Its credential** (§2). A request with none, or with one that fails a check, is refused, and learns nothing else.
2. **Its space.** Where the principal has no role in the space that the request names, the request is answered as `not_found`, exactly as it would be were there nothing of that name in a space that the principal can read. So a principal learns nothing of a space that is not its own, not even that something is there.
3. **Its permission.** Where the principal's role in the space does not hold the permission that the request needs, the request is refused as `forbidden`, with the permission's name and the role. Only a principal that has a role in the space is told so.

Only then is what the request names looked for, and its body read. What is not in the space is `not_found`. The [API](api.md) page says where a request's route and its body are judged among these, and how each refusal is written (§3, §4).

## 5. What is kept of who did what

access keeps each act of a principal that changed something: a start by name that made a run, a message that a run took, a stop, an answer, a label, a deployment that was made, and a record that was deleted. Of each it keeps the principal's name, the permission that the act used, what it was on, which is a run by its id or a deployment by its number, and the instant.

It keeps no act for a read or a plan, and none for a request that was refused. It keeps none for what a principal does as a worker: an attempt says itself which worker it was handed out to (worker §3), and a hand-in leaves its deliveries (providers §6). A request at the door has no principal, and its delivery says what it started (starts §4.3).

Acts are read with `read`, newest first, and may be asked for by principal, by permission, or by what they were on. An act is kept for as long as a run's record is, counted from its own instant ([record](record.md) §5).

## 6. What a server refuses in its settings

The [settings](settings.md) page says how an identity provider and a listed credential are written, and what else a start refuses (§3, §4). A server does not start where its settings:

1. are in production mode, and list no credential and name no identity provider;
2. name more than eight identity providers, mark more than one as the one for people, or mark one and say no address at which the server is reached (API §3), or one that is neither `https` nor, in development mode, at `127.0.0.1`, `[::1]` or `localhost`: a session's cookie is sent over TLS alone (§2.2), and a browser counts its own machine as that;
3. name an identity provider with no `audience`, with `keys` at an address that is neither `https` nor on the server's own machine, or with a `prefix` that is not written as §2.1 says;
4. name two identity providers with one `issuer` or one `prefix`, give one the prefix `listed` or `dev`, list two credentials under one name, or list one credential twice;
5. give a role that is not one of the four, a space whose name §1 does not admit, or a listed credential a name that is not written as a space's name is;
6. list a credential whose SHA-256 is not 64 lower-case hexadecimal digits.

## 7. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| | Law | Held by |
|---|---|---|
| A1 | **A space is closed.** No request reads or changes anything of a space in which its principal has no role, and its reply is the one that it would get were the thing not there | a suite over every route, with a credential for another space; so far `a_credential_for_another_space_finds_nothing_there`, over one call for each permission, each made for the test, asked with the credential of each role for another space, a listed one and a signed one, and with each of three bodies; and, through the program, `each_call_in_a_space_is_judged_before_it_is_answered`, over each call that the program serves in a space, asked by an operator of another space, by a listed credential and by a signed one |
| A2 | **No permission, no change.** A request whose principal's role does not hold the permission that it needs changes nothing, and reads nothing but its refusal | a suite over every route and every role, read from §3's table; so far `every_role_is_judged_by_the_table_over_every_call`, over one call for each permission, each made for the test, asked with the credential of each role for its space and for every space, a listed one and a signed one of each, which holds that a role without the permission is answered `forbidden` and that the body was not read; and, through the program, `each_call_in_a_space_is_judged_before_it_is_answered`, with a viewer and a worker of the space, by a listed credential and by a signed one of each |
| A3 | **An act names its principal.** Every act that is kept names exactly one principal: the one that the request's credential names | a suite over every route that changes something |

The three are access's to keep.

## 8. Words

These add to access's words.

| Word | Meaning | Whose |
|---|---|---|
| **signed credential** | a credential that an identity provider signed | access |
| **session** | the ID token of a person who signed in, kept by their browser until it ends or they sign out | access |
| **listed credential** | a credential that a server's settings list by its SHA-256, for a principal that no identity provider names | access |
| **development identity** | the one principal of the development mode | access |
| **check**, of a credential | one of the things that a server verifies of a credential, each by its name (§2.1, §2.3) | access |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| tenant, organisation, of what things are kept apart in | space |
| user, account, of who is asking | principal, or a person |
| issuer, of an outside system | identity provider. `issuer` is the name of one of its settings |
| API key, service account | listed credential, or signed credential |
| audit log | acts |
| grant, policy, scope, of what a principal may do here | a role's permissions. A scope is OpenID Connect's word for what a client asks an identity provider for |

## Why

**Why nothing creates a space.** A list of spaces would be a second statement of what the identity providers already say, which is who may work where. Two statements drift apart, and the mend is an act that someone must remember. With none, a space is ready when its first credential is, and a principal that may deploy in one space alone needs nobody with wider leave to make it first.

**Why four roles, and no way to write another.** Each role is a kind of principal that every installation has: one that watches, one that runs, one that changes what is live, and the code that does the work. A way to compose permissions is a language of its own, with its own mistakes, and four roles are read from one table.

**Why a worker reads nothing.** A worker's credential lives where an adopter's own code runs, beside the secrets of every outside system that the code speaks to. It is the credential most likely to leak, so it can do the least: ask for work and answer for it.

**Why a credential gives one role.** With one, what a request may do is read from one row of a table. A program that is to work and to deploy presents two credentials, and each can be taken away alone.

**Why another space's things are `not_found`, and not `forbidden`.** `forbidden` says that the thing is there. A name is often enough to learn from: a customer's, a project's.

**Why an identity provider's keys are never found from a credential.** A credential that could say where its own keys are could be signed by anyone.

**Why a failed check is named, and what was expected is not.** Which check failed is what the credential's owner needs to mend it. What was expected is what a stranger needs to pass it.

**Why a session is the identity provider's own credential.** A session that the server made would be one more thing to keep, to share between a server's copies and to end. The identity provider's credential is checked as every other is, by one piece of code, and ends by itself.

**Why acts are kept apart from what they changed.** A run's record goes when its time is up, and a deleted record is gone at once. Who deleted it is then the one fact that is still asked for.

**Why a refused request keeps no act.** It changed nothing, and anyone may send requests that are refused: a list of them is one that strangers write.
