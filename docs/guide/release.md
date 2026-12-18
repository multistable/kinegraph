<!-- SPDX-License-Identifier: Apache-2.0 -->
# Development builds

Each push to `main` that changes what the release is built from makes a development
build: the workflow `.github/workflows/release.yml` builds every artefact once,
proves each on its own platform, lists them in `SHA256SUMS`, attests them, and
publishes them under one name, `dev-<commit>`, the full commit id. The files go to
a pre-release of that tag on GitHub, and the image to
`ghcr.io/multistable/kinegraph:dev-<commit>`. A push that changes nothing the
release is built from makes none, so the newest `dev-<commit>` is the last commit
that changed what is built. Every development build carries the version of
`Cargo.toml`, so its commit names it, never its version. It is no release: nothing
reaches crates.io, PyPI or npm.

## Install one by its digest

```sh
gh release download dev-<commit> --repo multistable/kinegraph --pattern SHA256SUMS --pattern '<wheel>'
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify '<wheel>' --repo multistable/kinegraph --signer-workflow multistable/kinegraph/.github/workflows/release.yml
printf 'kinegraph-cli @ https://github.com/multistable/kinegraph/releases/download/dev-<commit>/<wheel> --hash=sha256:<its digest in SHA256SUMS>\n' > requirements.txt
uv pip install --require-hashes --requirements requirements.txt
```

The image is pinned by the digest that the run's summary gives, and checked with
`gh attestation verify oci://ghcr.io/multistable/kinegraph@sha256:<digest> --repo multistable/kinegraph`.

Anyone who can write to the repository can make a `dev-*` tag by hand; the
attestation's signer workflow is what tells the workflow's builds from such a tag.
Nothing deletes old development builds: a published pre-release is immutable, and
if one is deleted its tag name can never be used again.
