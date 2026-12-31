#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Installs the chart in a cluster and holds what runs there to the chart's `README.md`:
# the pod, what it answers, its page, and its store over a rollout, an upgrade, a stop
# for a copy and an install again. The job `cluster` of `.github/workflows/ci.yml` runs
# it, a phase a step, and a person can run it against a cluster of their own:
#
#     charts/kinegraph/ci/cluster.sh [<phase>]
#
# With a phase it runs that one, and with none each of `phases`, in their order. The
# cluster is the one that kubectl reaches. It holds no namespace `kinegraph`: the phase
# `chart` makes it, and the last phase removes the release and its store.
#
# It is told by variables, each path from the repository's root or whole:
#
# - `IMAGE` and `DIGEST`: the image's repository, and its digest, `sha256:<digest>`.
# - `WORK`: a folder that holds nothing of an earlier run. A phase writes there what it
#   read, and what a later one needs. Unless it is given, it is a runner's own
#   `RUNNER_TEMP`.
# - `ARCHIVES`: the folder of the program's archive and its wheel, for `answers` alone.
# - `KINEGRAPH` and `KINEGRAPH_URL`: the program, and the address of the release's
#   Service as this machine reaches it. The phase `answers` finds both.
#
# The phases `answers` and `browser` need what the job has and another machine may not,
# as each says above it. Where one is asked for alone and lacks it, it fails, so the job
# passes nothing by. In a run of them all it is passed by, with a line that says why.
#
# It needs helm, kubectl and jq, and bash 4 for `rollout.sh`. A phase ends as a step of
# the job's does: at the first command that fails, and a pipe as its last command. So
# where `kubectl logs` finds nothing, its error stands above jq's.
set -eu

phases=(chart pod answers browser made restart upgrade copy reinstall)

# Leaves the variable $1 with the value $2 for each phase after this one.
leaves() {
  printf 'export %s=%q\n' "$1" "$2" >> "$WORK/left"
}

# Says what the phase $1 needs and this machine lacks, and nothing where it lacks nothing.
lacks() {
  case $1 in
    answers)
      [ -n "${ARCHIVES:-}" ] || echo "the program's archive and its wheel, in \`ARCHIVES\`"
      ;;
    browser)
      [ -n "${KINEGRAPH:-}" ] && [ -n "${KINEGRAPH_URL:-}" ] && command -v google-chrome > /dev/null ||
        echo "the program in \`KINEGRAPH\`, the Service's address in \`KINEGRAPH_URL\`, and Chrome as \`google-chrome\`"
      ;;
  esac
}

# Kubernetes refuses a pod of the namespace that is not restricted.
chart() {
  kubectl create namespace kinegraph
  kubectl label namespace kinegraph pod-security.kubernetes.io/enforce=restricted
  helm install kinegraph charts/kinegraph --namespace kinegraph --set "image.repository=$IMAGE" --set "image.digest=$DIGEST" --set "access.credentials[0].name=ci" --set "access.credentials[0].role=viewer" --set "access.credentials[0].space=*" --set "access.credentials[0].sha256=$(printf '%064d' 0)" --wait --timeout 90s
}

# Holds the running pod to what the chart's page says of it. Of this, the `restricted`
# profile asks the user, the seccomp profile and the capabilities alone. `pod.jq` prints
# each thing that is not as it says.
pod() {
  kubectl get pods --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --output json > "$WORK/pods"
  jq '.items[] | {spec, status}' "$WORK/pods"
  jq --raw-output --arg image "$IMAGE@$DIGEST" --from-file charts/kinegraph/ci/pod.jq "$WORK/pods" > "$WORK/wrong"
  if [ -s "$WORK/wrong" ]; then
    sed 's/^/::error::the pod is not as the chart says: /' "$WORK/wrong"
    exit 1
  fi
}

# Asks the program, the installed wheel and the pod what the program is. It needs the
# archive and its wheel, and a cluster that kind made on this Linux machine. The wheel's
# command is asked by its full path, so that no other is. The pod is asked at its
# Service's own address, which the machine reaches through the node.
answers() {
  mkdir answers
  tar -xzf "$ARCHIVES"/*.tar.gz --strip-components 1 --directory answers --wildcards '*/kinegraph'
  python3 -m venv "$WORK/installed"
  "$WORK/installed/bin/python" -m pip install --no-index "$ARCHIVES"/*.whl
  cmp answers/kinegraph "$WORK/installed/bin/kinegraph"
  node=$(docker inspect --format '{{.NetworkSettings.Networks.kind.IPAddress}}' kinegraph-control-plane)
  address=$(kubectl get service kinegraph --namespace kinegraph --output jsonpath='{.spec.clusterIP}')
  sudo ip route add "$address/32" via "$node"
  leaves KINEGRAPH "$PWD/answers/kinegraph"
  leaves KINEGRAPH_URL "http://$address:5463"
  answers/kinegraph describe > answers/program
  "$WORK/installed/bin/kinegraph" describe > answers/wheel
  curl --fail --silent --show-error --max-time 20 "http://$address:5463/v1/describe" > answers/pod
  jq --exit-status '.ok and .result.program.name == "kinegraph"' answers/program
  sha256sum answers/program answers/wheel answers/pod
  cmp answers/program answers/wheel
  jq --compact-output .result.program answers/program > answers/described
  cmp answers/described answers/pod
}

# Loads the page from the pod in Chrome, and compares what it shows with what the
# program says. It needs the program, the Service's address, and the runner's Chrome,
# Node and pnpm.
browser() {
  # With no address the test would start a server of its own, and see no pod.
  echo "The page is loaded from ${KINEGRAPH_URL:?no step gave the address of the pod}"
  pnpm --dir ui install --frozen-lockfile
  pnpm --dir ui --recursive run test:program
}

# Holds that the first start made the store on its empty volume. The chart's store is a
# SQLite file on its claim, which the init container `migrate` moves before the server
# starts. The result of the line that `migrate` prints says what it found there: no
# `found` where it made the store, and the version where one was there. The cluster is
# new, so the first install had an empty claim.
made() {
  kubectl logs --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --container migrate | tee "$WORK/made"
  jq --exit-status '(.result | has("found") | not) and .result.left >= 1' "$WORK/made"
  leaves STORE_VERSION "$(jq .result.left "$WORK/made")"
}

# Starts the server again by a rollout, and holds that two pods were never there at once
# and that it finds the same store. On one node, a claim that one node mounts lets two
# pods mount it at once, and the server takes no hold on its store, so a rollout that ran
# two pods would pass every other phase. Only the pods that Kubernetes reports while a
# rollout runs can show it: `ci/rollout.sh` watches them, and holds that no two were there
# at once that could run a server, each counted until it is deleted or every one of its
# containers has ended.
restart() {
  charts/kinegraph/ci/rollout.sh kubectl rollout restart deployment kinegraph --namespace kinegraph
  kubectl get pods --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --output json > "$WORK/pods"
  jq --raw-output --arg image "$IMAGE@$DIGEST" --from-file charts/kinegraph/ci/pod.jq "$WORK/pods" > "$WORK/wrong"
  if [ -s "$WORK/wrong" ]; then
    sed 's/^/the pod started again is not as the chart says: /' "$WORK/wrong"
    exit 1
  fi
  kubectl logs --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --container migrate | tee "$WORK/found"
  jq --exit-status --argjson version "$STORE_VERSION" '.result.found == $version and .result.left == $version' "$WORK/found"
}

# Upgrades the release with other settings, and holds that two pods were never there at
# once.
upgrade() {
  # A list given by `--set` is given whole: the first credential is given again.
  charts/kinegraph/ci/rollout.sh helm upgrade kinegraph charts/kinegraph --namespace kinegraph --reuse-values --set "access.credentials[0].name=ci" --set "access.credentials[0].role=viewer" --set "access.credentials[0].space=*" --set "access.credentials[0].sha256=$(printf '%064d' 0)" --set "access.credentials[1].name=upgrade" --set "access.credentials[1].role=viewer" --set "access.credentials[1].space=*" --set "access.credentials[1].sha256=$(printf '%064d' 1)" --wait --timeout 90s
  kubectl logs --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --container migrate | tee "$WORK/found"
  jq --exit-status --argjson version "$STORE_VERSION" '.result.found == $version and .result.left == $version' "$WORK/found"
}

# Stops the server by an upgrade, waits until its pod is gone, and starts it again: the
# three lines of the chart's page that stop the server for a copy of its volume and start
# it again, with another list of credentials in place of another image. Helm, the
# release's one manager, gives `replicas` both times.
copy() {
  helm upgrade kinegraph charts/kinegraph --namespace kinegraph --reuse-values --set replicas=0 --wait --timeout 90s
  kubectl wait --for=delete pod --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --timeout 90s
  kubectl get pods --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --output json > "$WORK/pods"
  left=$(jq '.items | length' "$WORK/pods")
  if [ "$left" != 0 ]; then
    echo "$left pods of the release were there once the server was stopped, and not 0"
    exit 1
  fi
  # A list given by `--set` is given whole: the first credential alone again.
  helm upgrade kinegraph charts/kinegraph --namespace kinegraph --reset-then-reuse-values --set replicas=1 --set "access.credentials[0].name=ci" --set "access.credentials[0].role=viewer" --set "access.credentials[0].space=*" --set "access.credentials[0].sha256=$(printf '%064d' 0)" --wait --timeout 90s
  kubectl get pods --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --output json > "$WORK/pods"
  jq --raw-output --arg image "$IMAGE@$DIGEST" --from-file charts/kinegraph/ci/pod.jq "$WORK/pods" > "$WORK/wrong"
  if [ -s "$WORK/wrong" ]; then
    sed 's/^/the pod started again is not as the chart says: /' "$WORK/wrong"
    exit 1
  fi
  kubectl logs --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --container migrate | tee "$WORK/found"
  jq --exit-status --argjson version "$STORE_VERSION" '.result.found == $version and .result.left == $version' "$WORK/found"
}

# Uninstalls, holds that the claim is kept, installs again and holds that it finds the
# same store, then removes the claim.
reinstall() {
  helm get values kinegraph --namespace kinegraph --output yaml > "$WORK/values.yaml"
  helm uninstall kinegraph --namespace kinegraph
  kubectl wait --for=delete pod --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --timeout 90s
  deleting=$(kubectl get persistentvolumeclaim kinegraph --namespace kinegraph --output jsonpath='{.metadata.deletionTimestamp}')
  if [ -n "$deleting" ]; then
    echo "the uninstall removed the claim: it is being deleted since $deleting"
    exit 1
  fi
  kubectl get pods --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --output json > "$WORK/pods"
  left=$(jq '.items | length' "$WORK/pods")
  if [ "$left" != 0 ]; then
    echo "$left pods of the release were there once the uninstall and the wait for its pod had returned, and not 0"
    exit 1
  fi
  helm install kinegraph charts/kinegraph --namespace kinegraph --values "$WORK/values.yaml" --wait --timeout 90s
  kubectl logs --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --container migrate | tee "$WORK/found"
  jq --exit-status --argjson version "$STORE_VERSION" '.result.found == $version and .result.left == $version' "$WORK/found"
  helm uninstall kinegraph --namespace kinegraph
  kubectl wait --for=delete pod --namespace kinegraph --selector app.kubernetes.io/name=kinegraph,app.kubernetes.io/instance=kinegraph --timeout 90s
  kubectl delete persistentvolumeclaim kinegraph --namespace kinegraph --wait --timeout 90s
}

if [ "$#" = 0 ]; then
  : "${IMAGE:?}" "${DIGEST:?}"
  asked=("${phases[@]}")
elif [ "$#" = 1 ] && [[ " ${phases[*]} " == *" $1 "* ]]; then
  asked=("$1")
else
  echo "usage: charts/kinegraph/ci/cluster.sh [<phase>], where <phase> is one of ${phases[*]}, and with none each runs in that order. The script's head says what it is told." >&2
  exit 2
fi

cd "$(dirname "$0")/../../.."
WORK=$(cd "${WORK:-${RUNNER_TEMP:?give a folder to write in, in the variable WORK}}" && pwd)
for phase in "${asked[@]}"; do
  if [ -f "$WORK/left" ]; then
    . "$WORK/left"
  fi
  if [ "$#" = 0 ]; then
    lacked=$(lacks "$phase")
    echo "$phase${lacked:+: passed by, since it needs $lacked}"
    [ -z "$lacked" ] || continue
  fi
  "$phase"
done
