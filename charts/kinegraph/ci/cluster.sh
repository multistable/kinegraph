#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Installs the chart in a cluster and holds what runs there to the chart's `README.md`:
# the pod, what it answers, its page, a project that is deployed to it and run, and its
# store over a rollout, an upgrade, a stop for a copy and an install again. The job
# `cluster` of `.github/workflows/ci.yml` runs it, a phase a step, and a person can run it
# against a cluster of their own:
#
#     charts/kinegraph/ci/cluster.sh [<phase>]
#
# With a phase it runs that one, and with none each of `phases`, in their order. The
# cluster is the one that kubectl reaches. It holds no namespace `kinegraph`: the phase
# `chart` makes it, and the last phase removes the release and its store.
#
# It is told by variables:
#
# - `IMAGE` and `DIGEST`: the image's repository, and its digest, `sha256:<digest>`.
# - `WORK`: a folder that holds nothing of an earlier run. A phase writes there what it
#   read, and what a later one needs. Unless it is given, it is a runner's own
#   `RUNNER_TEMP`.
# - `ARCHIVES`: the folder of the program's archive and its wheel, for `answers` alone.
# - `KINEGRAPH` and `KINEGRAPH_URL`: the program, by its whole path, and the address of
#   the release's Service as this machine reaches it, which outlives a pod, as a port that
#   `kubectl port-forward` forwards does not. The phase `answers` finds both.
#
# A `WORK` or an `ARCHIVES` that is no whole path is read from the repository's root.
#
# The phases `answers`, `browser` and `run` need what the job has and another machine may
# not, as each says above it. One that is asked for alone fails where it lacks any of it,
# so the job passes nothing by. A run of them all passes by `answers` where `ARCHIVES` is
# not given, `browser` where it finds no program, no address or no Chrome, and `run` where
# it finds no program, no address or no uv, each with a line that says so.
#
# It needs helm, kubectl and jq, and bash 4 for `rollout.sh`. A phase ends as a step of
# the job's does: at the first command that fails, and a pipe as its last command. So
# where `kubectl logs` finds nothing, its error stands above jq's.
set -eu

phases=(chart pod answers browser run made restart upgrade copy reinstall)

# Leaves the variable $1 with the value $2 for each phase after this one.
leaves() {
  printf 'export %s=%q\n' "$1" "$2" >> "$WORK/left"
}

# Makes a listed credential from the system's random source, in the file of `$WORK` that
# is named for $1, which its owner alone reads, and says its SHA-256. The credential is
# no command's argument and is never printed.
credential() {
  (umask 077 && head -c 32 /dev/urandom | base64 | tr '+/' '-_' | tr -d '=\n' > "$WORK/$1.credential")
  sha256sum < "$WORK/$1.credential" | cut -d' ' -f1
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
    run)
      [ -n "${KINEGRAPH:-}" ] && [ -n "${KINEGRAPH_URL:-}" ] && command -v uv > /dev/null ||
        echo "the program in \`KINEGRAPH\`, the Service's address in \`KINEGRAPH_URL\`, and \`uv\`"
      ;;
  esac
}

# Kubernetes refuses a pod of the namespace that is not restricted. The release lists four
# credentials: `ci`, whose text no one knows, and the three of the phase `run`, each for
# one space alone and with the least role that its lines need: `admin` alone deploys,
# `operator` starts a run and reads it, and `worker` takes jobs and reads nothing.
chart() {
  kubectl create namespace kinegraph
  kubectl label namespace kinegraph pod-security.kubernetes.io/enforce=restricted
  cat > "$WORK/credentials.yaml" << VALUES
settings:
  access:
    credentials:
      - {name: ci, role: viewer, space: "*", sha256: "$(printf '%064d' 0)"}
      - {name: deployer, role: admin, space: shop, sha256: "$(credential deployer)"}
      - {name: starter, role: operator, space: shop, sha256: "$(credential starter)"}
      - {name: worker, role: worker, space: shop, sha256: "$(credential worker)"}
VALUES
  helm install kinegraph charts/kinegraph --namespace kinegraph --set "image.repository=$IMAGE" --set "image.digest=$DIGEST" --values "$WORK/credentials.yaml" --wait --timeout 90s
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
  mkdir "$WORK/answers"
  tar -xzf "$ARCHIVES"/*.tar.gz --strip-components 1 --directory "$WORK/answers" --wildcards '*/kinegraph'
  python3 -m venv "$WORK/installed"
  "$WORK/installed/bin/python" -m pip install --no-index "$ARCHIVES"/*.whl
  cmp "$WORK/answers/kinegraph" "$WORK/installed/bin/kinegraph"
  node=$(docker inspect --format '{{.NetworkSettings.Networks.kind.IPAddress}}' kinegraph-control-plane)
  address=$(kubectl get service kinegraph --namespace kinegraph --output jsonpath='{.spec.clusterIP}')
  sudo ip route add "$address/32" via "$node"
  leaves KINEGRAPH "$WORK/answers/kinegraph"
  leaves KINEGRAPH_URL "http://$address:5463"
  "$WORK/answers/kinegraph" describe > "$WORK/answers/program"
  "$WORK/installed/bin/kinegraph" describe > "$WORK/answers/wheel"
  curl --fail --silent --show-error --max-time 20 "http://$address:5463/v1/describe" > "$WORK/answers/pod"
  jq --exit-status '.ok and .result.program.name == "kinegraph"' "$WORK/answers/program"
  sha256sum "$WORK/answers/program" "$WORK/answers/wheel" "$WORK/answers/pod"
  cmp "$WORK/answers/program" "$WORK/answers/wheel"
  jq --compact-output .result.program "$WORK/answers/program" > "$WORK/answers/described"
  cmp "$WORK/answers/described" "$WORK/answers/pod"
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

# Deploys a project to the release and runs its workflow to its end: the lines of the
# chart's page under "Deploy a project and run it", with the Service's address in place of
# a forwarded port. The library that the project's worker is written with is a wheel that
# the release's own commands build from this checkout. It needs the program, the Service's
# address, uv, and the three credentials that the phase `chart` made. The worker is ended
# however the phase ends, and where it ends badly, what the worker wrote is said last.
run() (
  uv venv --no-config --python "$(python3 -I packaging/package.py runtime python)" "$WORK/wheel-env"
  uv pip install --no-config --python "$WORK/wheel-env" --require-hashes --only-binary :all: -r packaging/wheel/build.txt
  "$WORK/wheel-env/bin/python" -I packaging/package.py client --out "$WORK/wheels"
  # The project has no lock. So no release younger than 14 days is taken, as a bad one is
  # most often withdrawn in its first days. The cache is the phase's own: uv keeps a wheel
  # by its folder and its name, and all builds of one version have one name.
  export UV_FIND_LINKS="$WORK/wheels" UV_EXCLUDE_NEWER="14 days" UV_CACHE_DIR="$WORK/uv-cache"
  export KINEGRAPH_SERVER="$KINEGRAPH_URL" KINEGRAPH_SPACE=shop
  cd "$WORK"
  "$KINEGRAPH" init refunds | tee initialized
  jq --exit-status .ok initialized
  # The words of `command` in the project's `kinegraph.toml`, in the project's folder.
  (cd refunds && KINEGRAPH_CREDENTIAL_FILE=../worker.credential exec uv run worker.py) > worker 2>&1 &
  worker=$!
  trap 'ended=$?; kill "$worker" 2> /dev/null || true; wait "$worker" || true; [ "$ended" = 0 ] || sed "s/^/the worker wrote: /" worker' EXIT
  KINEGRAPH_CREDENTIAL_FILE=deployer.credential "$KINEGRAPH" releases deploy refunds | tee deployed
  jq --exit-status .ok deployed
  KINEGRAPH_CREDENTIAL_FILE=starter.credential "$KINEGRAPH" runs start refunds --event @refunds/event.json | tee started
  jq --exit-status '.result.verdict == "started"' started
  KINEGRAPH_CREDENTIAL_FILE=starter.credential "$KINEGRAPH" runs wait "$(jq --raw-output .result.run started)" | tee waited
  jq --exit-status '.result.run.status == "completed"' waited
)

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
# containers has ended. Then it reads the record of the run that the phase `run` waited
# for, where it did, and holds it to be the same. The list of credentials is the install's.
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
  if [ -f "$WORK/waited" ]; then
    # The Service sends calls to the new pod a moment after the pod is ready.
    curl --fail --silent --show-error --output /dev/null --max-time 5 --retry 30 --retry-delay 1 --retry-max-time 30 --retry-connrefused "$KINEGRAPH_URL/readyz"
    KINEGRAPH_CREDENTIAL_FILE="$WORK/starter.credential" "$KINEGRAPH" runs read "$(jq --raw-output .result.run.run "$WORK/waited")" --server "$KINEGRAPH_URL" --space shop | tee "$WORK/read"
    jq --slurp --exit-status '.[1].ok and .[0].result == .[1].result' "$WORK/waited" "$WORK/read"
  fi
}

# Upgrades the release with other settings, and holds that two pods were never there at
# once.
upgrade() {
  # A list given by `--set` is given whole. This one holds `ci`'s credential again, and one
  # of its own, so that it is another list and a new pod starts. The three of the phase
  # `run` are left out, as no phase after `restart` presents one.
  charts/kinegraph/ci/rollout.sh helm upgrade kinegraph charts/kinegraph --namespace kinegraph --reuse-values --set "settings.access.credentials[0].name=ci" --set "settings.access.credentials[0].role=viewer" --set "settings.access.credentials[0].space=*" --set "settings.access.credentials[0].sha256=$(printf '%064d' 0)" --set "settings.access.credentials[1].name=upgrade" --set "settings.access.credentials[1].role=viewer" --set "settings.access.credentials[1].space=*" --set "settings.access.credentials[1].sha256=$(printf '%064d' 1)" --wait --timeout 90s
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
  # A list given by `--set` is given whole. This one holds `ci`'s credential alone, so that
  # it is another list than the one before.
  helm upgrade kinegraph charts/kinegraph --namespace kinegraph --reset-then-reuse-values --set replicas=1 --set "settings.access.credentials[0].name=ci" --set "settings.access.credentials[0].role=viewer" --set "settings.access.credentials[0].space=*" --set "settings.access.credentials[0].sha256=$(printf '%064d' 0)" --wait --timeout 90s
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
