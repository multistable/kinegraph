#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Holds the chart to what can be seen of it with no cluster. It needs helm alone.
#
# - `ci/default-values.yaml`, where every value is set, passes helm's own check, and
#   renders a Deployment and a Service and nothing else: so no Secret, above all.
# - Each file of `ci/refused/`, laid over those values, is refused with the words
#   that its line "Helm says" gives, so that it is refused for its own fault.
#
# What the running pod is held to, the job `cluster` of `.github/workflows/ci.yml`
# reads from the pod.
set -euo pipefail

chart=$(cd "$(dirname "$0")/.." && pwd)
values=$chart/ci/default-values.yaml
wrong=0

# Says what is wrong with a file, as helm does.
finding() {
  echo "[ERROR] $1: $2"
  wrong=1
}

helm lint --strict "$chart" --values "$values"

kinds=$(helm template kinegraph "$chart" --values "$values" | sed -n 's/^kind: //p' | sort | xargs)
if [ "$kinds" != "Deployment Service" ]; then
  finding templates/ "the chart renders '$kinds', and it renders a Deployment and a Service alone"
fi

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
