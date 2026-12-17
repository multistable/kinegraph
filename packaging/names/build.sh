#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Builds each placeholder of this folder, and refuses one that holds anything
# but its readme, its licence and what its registry needs. It publishes nothing.
#
#   packaging/names/build.sh OUT
#
# OUT is a folder that does not exist yet, outside the repository, since cargo
# refuses a crate that stands uncommitted inside one. It receives
#   pypi/<name>/<name>-0.0.1-py3-none-any.whl
#   crates/<name>/      the crate's source with its licence, as `cargo publish` takes it
#   npm/kinegraph-0.0.1.tgz
# It needs uv, cargo and npm. uv takes no release newer than the date below, so
# that two runs build with the same tools.
set -euo pipefail

export UV_EXCLUDE_NEWER="2026-12-03T00:00:00Z"
readonly TWINE="twine==7.0.0"

if [ "$#" -ne 1 ] || [ -e "$1" ]; then
  echo "build.sh: give one folder that does not exist yet, for example: packaging/names/build.sh /tmp/names" >&2
  exit 2
fi

names=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$names/../.." && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Copies the package in folder $1 to $2, with the repository's licence beside it.
stage() {
  mkdir -p "$(dirname "$2")"
  cp -R "$1" "$2"
  cp "$root/LICENSE" "$root/NOTICE" "$2/"
}

# Reads the files of the archive $1 from standard input, one a line, and stops
# the build unless they are exactly the other arguments.
holds() {
  local archive=$1
  shift
  if ! diff <(printf '%s\n' "$@" | LC_ALL=C sort) <(LC_ALL=C sort); then
    echo "build.sh: $archive does not hold exactly what a placeholder may hold (< expected, > found)" >&2
    exit 1
  fi
  echo "$archive holds $# files, as it should"
}

for folder in "$names"/pypi/*/; do
  name=$(basename "$folder")
  stage "$names/pypi/$name" "$work/pypi/$name"
  uv build --quiet --wheel --out-dir "$out/pypi/$name" "$work/pypi/$name"
  # uv leaves a .gitignore beside what it builds, and PyPI's action uploads the folder.
  rm -f "$out/pypi/$name/.gitignore"
  stem=${name//-/_}-0.0.1
  info=$stem.dist-info
  unzip -Z1 "$out/pypi/$name/$stem-py3-none-any.whl" |
    holds "pypi/$name" "$info/METADATA" "$info/RECORD" "$info/WHEEL" "$info/licenses/LICENSE" "$info/licenses/NOTICE"
done
uvx --quiet --from "$TWINE" twine check --strict "$out"/pypi/*/*.whl

for folder in "$names"/crates/*/; do
  name=$(basename "$folder")
  stage "$names/crates/$name" "$out/crates/$name"
  cargo package --quiet --manifest-path "$out/crates/$name/Cargo.toml" --target-dir "$work/target"
  top=$name-0.0.1
  tar -tzf "$work/target/package/$top.crate" |
    holds "crates/$name" "$top/Cargo.lock" "$top/Cargo.toml" "$top/Cargo.toml.orig" "$top/LICENSE" "$top/NOTICE" "$top/README.md" "$top/src/lib.rs"
done

stage "$names/npm/kinegraph" "$work/npm/kinegraph"
mkdir "$out/npm"
npm pack --silent --ignore-scripts --pack-destination "$out/npm" "$work/npm/kinegraph" > /dev/null
tar -tzf "$out/npm/kinegraph-0.0.1.tgz" |
  holds "npm/kinegraph" package/LICENSE package/NOTICE package/README.md package/package.json

echo "build.sh: every placeholder is built in $out, and nothing is published"
