`crates/contexts/access/` is the context access: who is asking, in which space, and whether they may. Its page is [`docs/spec/access.md`](../../../docs/spec/access.md), and its contract [`docs/spec/principals.md`](../../../docs/spec/principals.md). The hubs above it hold for it too.

## Rules

- **access uses no other context:** it is at the bottom of the map. Held by the check `map`.
- **access keeps no list of spaces.** A space is there for every principal that has a role in it (principals §1), and what was deployed in one is releases' to know: access asks it through the port of `ports/deployed-spaces`, whose adapter a host hands it. Held by a reader.
- **Where the port does not say the spaces, it says why, and `whoami` answers that why:** `unavailable` where what keeps the deployments did not serve the call, and `internal_error` where it answered and what it holds of them cannot be read back (API §4). Held by `whoami_says_why_the_deployments_were_not_read`.
- **What an identity provider's keys say of a signature is a fact that the server fetches:** the judge asks for it through the port of `ports/identity-provider-keys`, and the judge fetches nothing else. The checks before it and after it are the domain's, in the page's order (principals §2.1), and no claim but `iss` is read before it. Held by `the_keys_are_asked_only_where_no_check_before_them_decides`, `what_a_credential_writes_is_refused_at_the_check_that_reads_it` and `a_signed_credential_is_refused_at_the_first_check_that_it_fails`.
- **The names that a reply or a refusal writes,** a space's, a role's, a permission's and a check's, are the types of `crates/formats/access`, and stand nowhere else. Held by a reader.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `api/requests`: the judge of every request, in API §3's order, over the calls that a host puts together from each context's; beside it, the reading of an admitted call's body that a published schema states, validated against its call's definition, a value that it carries held to a value's bound (bounds §1), and read by its type; the replies of a refusal; access's own call, `whoami`; and, among its tests, `replied.rs`, a reply as a test reads it and what a request is sent with, which the tests of every crate of routes include by its path.
- `application/whoami`: what `whoami` answers each kind of principal (principals §3).
- `infrastructure/identity-provider-keys-http`: the adapter that reads each identity provider's keys over HTTP, keeps them for as long as they count, and verifies a signature by `ring`; and, in its tests, `signing.rs`, a key that a test makes and signs with, which the program's tests include by its path.
- `ports/identity-provider-keys`: the port by which access asks whether an identity provider's key signed a credential (principals §2.1), with its suite, and its `answering.rs`.
- `ports/deployed-spaces`: the port by which access learns the spaces in which something was deployed, with which a credential for every space is answered (principals §3); the suite that each adapter passes, which `crates/utils/at-once` runs with no runtime; and, in its tests, `answering.rs`, the adapter that the tests of its callers include by its path.
- `domain/principals`: a credential read into its principal, a listed one at once and a signed one once its keys have proved it, with the origin rule, and the principal judged in a space by the table of roles (principals §2 to §4); in its tests, `jws.rs`, by which they, those of `api/requests` and the program's write a signed credential.

## Language

Owns, as its page defines them: **space**, **principal**, **credential**, **identity provider**, **role**, **permission**, **act**, **secret name** and **connection**; and, as its contract defines them, **signed credential**, **session**, **listed credential**, **development identity** and a credential's **check**.

Reads from below: a value's bound (bounds §1), which graphs' format states for every value of the program, and which `api/requests` reads. What it never says, and what it says at a boundary instead, are its page's.
