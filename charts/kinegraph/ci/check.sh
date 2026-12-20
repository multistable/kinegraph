#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Holds the chart to what can be seen of it with no cluster. It needs helm alone.
#
# - `ci/default-values.yaml`, where every value is set, passes helm's own check.
# - The values that the schema takes, those of `values.yaml` and those of
#   `ci/default-values.yaml` are the same ones, and each is in what the chart renders:
#   so none is taken and then ignored.
# - With every value set, with the image and a credential alone, and as a part of
#   another chart, it renders a ConfigMap, a Deployment and a Service and nothing
#   else: so no Secret, above all. The Service is of the type `ClusterIP`.
# - Each file of `ci/refused/`, laid over those values, is refused with the words
#   that its line "Helm says" gives, so that it is refused for its own fault.
#
# What the running pod is held to is in `ci/pod.jq`.
set -euo pipefail

chart=$(cd "$(dirname "$0")/.." && pwd)
values=$chart/ci/default-values.yaml
wrong=0

# Says what is wrong with a file, as helm does.
finding() {
  echo "[ERROR] $1: $2"
  wrong=1
}

# Renders the chart with the other arguments, as $1 says, and holds what it renders.
renders() {
  local how=$1 rendered kinds
  shift
  if ! rendered=$(helm template kinegraph "$chart" "$@" 2>&1); then
    finding templates/ "with $how, the chart does not render: ${rendered//$'\n'/ }"
    return
  fi
  kinds=$(sed -n 's/^kind: //p' <<< "$rendered" | sort | xargs)
  if [ "$kinds" != "ConfigMap Deployment Service" ]; then
    finding templates/ "with $how, the chart renders '$kinds', and it renders a ConfigMap, a Deployment and a Service alone"
  fi
  if ! grep --quiet --line-regexp '  type: ClusterIP' <<< "$rendered"; then
    finding templates/service.yaml "with $how, the Service is not of the type ClusterIP"
  fi
}

helm lint --strict "$chart" --values "$values"

# The first level alone: `global` is Helm's own, which the chart reads nothing of.
names() { sed -nE 's/^([A-Za-z]+):.*/\1/p' "$1" | sort | xargs; }
taken=$(sed -nE 's/^    "([A-Za-z]+)": \{.*/\1/p' "$chart/values.schema.json" | grep -vx global | sort | xargs)
for file in values.yaml ci/default-values.yaml; do
  if [ "$(names "$chart/$file")" != "$taken" ]; then
    finding "$file" "it has the values '$(names "$chart/$file")', and the schema takes '$taken'"
  fi
done
full=$(helm template kinegraph "$chart" --values "$values")
while read -r value; do
  if ! grep --quiet --fixed-strings --word-regexp -e "$value" <<< "$full"; then
    finding ci/default-values.yaml "the chart takes the value '$value', and renders it nowhere"
  fi
done < <(sed -nE 's/^[^#]*: ([^ ]+)$/\1/p' "$values")

# The second repository is of the hardest form that a registry takes. A server in
# production does not start with no credential, so one is required.
image=(--set "image.digest=sha256:$(printf '%064d' 0)")
credential=(
  --set "access.credentials[0].name=ci" --set "access.credentials[0].role=viewer"
  --set "access.credentials[0].space=*" --set "access.credentials[0].sha256=$(printf '%064d' 0)"
)
renders "every value set" --values "$values"
renders "the image and a credential alone" "${image[@]}" "${credential[@]}" --set image.repository=registry.example:5000/a__b/c--d.e
renders "the values that Helm gives a part of another chart" --values "$values" --set global.any=thing

for refused in "$chart"/ci/refused/*.yaml; do
  name=ci/refused/$(basename "$refused")
  words=$(sed -n 's/^# Helm says: //p' "$refused")
  if [ -z "$words" ]; then
    finding "$name" "it has no line 'Helm says'"
  elif said=$(helm template kinegraph "$chart" --values "$values" --values "$refused" 2>&1); then
    finding "$name" "the chart takes it"
  elif [[ $said != *"$words"* ]]; then
    finding "$name" "it is refused, and not with '$words': ${said//$'\n'/ }"
  else
    echo "refused, as it should be: $name"
  fi
done

exit "$wrong"
