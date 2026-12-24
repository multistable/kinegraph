#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Runs the command that its words give, which starts a rollout of the release
# `kinegraph` in the namespace `kinegraph`, while it watches the release's pods. It
# waits until the rollout is done and the pods that were there before it are
# deleted, so that a step after it reads the new pod alone. Then it holds what it
# watched to `rollout.jq`: it prints each thing that is not as the chart's
# `README.md` says, and what it watched, an event a line, and exits 1 where there
# is one. The job `cluster` of `.github/workflows/ci.yml` runs it for a restart and
# for an upgrade. It needs kubectl and jq.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
pods=(--namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph)
mapfile -t before < <(kubectl get pods "${pods[@]}" --output name)
watched=$(mktemp)
kubectl get pods "${pods[@]}" \
  --watch --output-watch-events --output json > "$watched" &
watch=$!
trap 'kill "$watch" 2> /dev/null || true' EXIT

# The watch's first event is the pod that is there: the rollout starts after it.
for _ in $(seq 30); do
  [ -s "$watched" ] && break
  sleep 1
done
"$@"
kubectl rollout status deployment kinegraph --namespace kinegraph --timeout 90s
# A pod whose containers have ended is still listed until the kubelet has let go of
# its volumes.
if [ "${#before[@]}" -gt 0 ]; then
  kubectl wait --for=delete "${before[@]}" --namespace kinegraph --timeout 90s
fi
# The watch may have ended already.
kill "$watch" 2> /dev/null || true
wait "$watch" 2> /dev/null || true

wrong=$(jq --slurp --raw-output --from-file "$here/rollout.jq" "$watched")
if [ -n "$wrong" ]; then
  echo "$wrong"
  # What was watched, an event a line: its type, the pod, its phase, and whether it is
  # being deleted. It tells a rollout that ran two servers from a filter that is wrong.
  echo "what the watch saw:"
  jq --raw-output '"\(.type) \(.object.metadata.name) \(.object.status.phase // "none") \(if .object.metadata.deletionTimestamp then "being deleted" else "not being deleted" end)"' "$watched"
  exit 1
fi
