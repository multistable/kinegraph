<!-- SPDX-License-Identifier: Apache-2.0 -->
# Development builds

Each push to `main` that changes what the release is built from makes a development
build: the workflow `.github/workflows/release.yml` builds every artefact once,
lists them in `SHA256SUMS`, attests them, and publishes them under one name,
`dev-<commit>`, the full commit id. It publishes once the Linux programs have run on
Alpine and the clients have read what the program says. The same run also runs each
platform's program on its own platform and is red when one fails, but the
development build does not wait for those runs: GitHub's Apple-silicon runner often
does not come at all. A release waits for every run. The files go to
a pre-release of that tag on GitHub, and the image to
`ghcr.io/multistable/kinegraph:dev-<commit>`. A push that changes nothing the
release is built from makes none, so the newest `dev-<commit>` is the last commit
that changed what is built. Every development build carries the version of
`Cargo.toml`, so its commit names it, never its version. It is no release: nothing
reaches crates.io, PyPI or npm.

Beside the program's archives, wheels and image, a build holds the program on npm,
under no scope: a package for each platform (`kinegraph-cli-<platform>`) and
`kinegraph-cli`, which chooses among them; and the two clients: the Python package
`kinegraph` (a wheel and its source) and the TypeScript package `kinegraph`. Each
platform's program has a bill
of materials, `<archive>.cdx.json`. Nothing else has one: a platform's npm package
holds the program of the archive whose bill that is, `kinegraph-cli` and the
TypeScript client hold no dependency, and the Python client's one dependency is a
range that its installer chooses, not a file that the build holds.

## Install one by its SHA-256

```sh
gh release download dev-<commit> --repo multistable/kinegraph --pattern SHA256SUMS --pattern '<wheel>'
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify '<wheel>' --repo multistable/kinegraph --signer-workflow multistable/kinegraph/.github/workflows/release.yml
printf 'kinegraph-cli @ https://github.com/multistable/kinegraph/releases/download/dev-<commit>/<wheel> --hash=sha256:<its SHA-256 in SHA256SUMS>\n' > requirements.txt
uv pip install --require-hashes --requirements requirements.txt
```

The image is pinned by the digest that the run's summary gives, and checked with
`gh attestation verify oci://ghcr.io/multistable/kinegraph@sha256:<digest> --repo multistable/kinegraph`.

Anyone who can write to the repository can make a `dev-*` tag by hand; the
attestation's signer workflow is what tells the workflow's builds from such a tag.
Nothing deletes old development builds: a published pre-release is immutable, and
if one is deleted its tag name can never be used again.

# Releases

A release publishes the same files to npm, PyPI, the image's package and a
release on GitHub, in that order, from a run of `release.yml` on `main` whose version
has no tag `v<version>` yet, as `package.py untagged` says from what `git ls-remote`
finds. A push to `main` runs the publishing jobs only when the version is also
stable, a version with no pre-release part (`package.py stable`); a run started by
hand runs them for any untagged version. Each publishing job runs behind
the environment `release`, whose reviewer approves the run while it has one. Each
first runs `packaging/gate.py`, which reads the environment as GitHub holds it and
refuses unless it admits `main` alone and lets no administrator bypass it; then it
checks every file it takes against the run's `SHA256SUMS`.

Until 0.1.0 every release is a dry run. The value `RELEASE` at the top of the
workflow says `dry`, and while it does, each job makes its registry's dry run and
reaches no step that publishes: npm publishes each package with its publishing
step's own arguments to an address nothing listens on; PyPI's files are checked by
`twine check --strict`, and the image of the action that uploads them by its
digest; the image's layout is read as a push would read it; and the release on
GitHub is said, not made.

npm takes a trusted publisher only in the settings of a package that exists, and
no workflow can make a package's first version. So just before the first release
whose value says `real`, each of the program's packages, `kinegraph-cli` and
each platform's `kinegraph-cli-<platform>`, gets a first version published by hand with the
second factor, at a version no release publishes, such as `0.0.1`, as the client's
is. Never the release's own version: npm takes a name and a version once, and the
release uploads every file of its version and skips none, so it would stop at that
file. Within two days of it each gets its trusted publisher, which names the
repository, `release.yml` and the environment `release`, and allows `npm publish`;
one that allows staging alone refuses the release's upload:

```sh
npm trust github <package> --repo multistable/kinegraph --file release.yml --env release --allow-publish
```

The TypeScript client `kinegraph`, which exists, needs its trusted publisher alone.
Until each has one, npm refuses the first upload for want of a credential, and every
job behind it is skipped.

Each trusted publisher, on PyPI and on npm alike, names the environment `release`, so
that a job outside it, such as the development build, which signs with the run's
identity on every push to `main`, can publish nothing under the release's identity.

## The release pull request

`.github/workflows/release-pr.yml` keeps one pull request open with the next version
and the changelog, written by release-please from the titles of the commits on
`main` (`.github/release-please-config.json` and its manifest); it creates
`CHANGELOG.md` with its first pull request. It rewrites the
workspace's version in `Cargo.toml` and every entry of `Cargo.lock` with no
`source`: every crate of the workspace takes the workspace's version, and that entry
rests on it. Merging it makes the version stable and untagged, and the push starts
the release. The pull request is opened with the token of the release App, since one
opened with a run's own token starts no workflow, and the job is skipped until the
App's client id is set as the variable `RELEASE_APP_CLIENT_ID`; munus writes its
App's client id in the workflow, which this one cannot until the App exists.

The job runs in the environment `release-pr`. The owner writes the App's key as that
environment's secret `RELEASE_APP_PEM`, never as a secret of the repository: the
environment admits `main` alone, so a workflow of no other branch reads the key, and
a repository's own secret is read by a workflow of any branch. The environment has no
reviewer, unlike `release`: the job runs on every push to `main` and publishes
nothing. The client id is a variable of the repository: it is no secret, and the
job's condition reads it.

It proposes 0.1.0, and stays open until the owner says release. It changes
`Cargo.toml`, a code owner's file, and a bot wrote it, which `cargo xtask land` does
not take, so the owner approves and merges it at GitHub.

Between that merge and the release that makes the tag, the version is stable and untagged: every later push to `main` that runs `release.yml` asks to publish and waits for the reviewer of the environment `release`, and the runs queue behind it, so development builds are dropped. It ends with the release that makes the tag, or with a revert of the release pull request's merge, which makes the version a pre-release again. The pull request is not merged while `RELEASE` says `dry`: the release would publish nothing and make no tag, and the state would stay.
