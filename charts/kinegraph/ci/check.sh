#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Holds the chart to what can be seen of it with no cluster. It needs helm alone.
#
# - `ci/default-values.yaml`, where every value is set, passes helm's own check.
# - The values that the schema takes, those of `values.yaml` and those of
#   `ci/default-values.yaml` are the same ones, and each is in what the chart renders:
#   so none is taken and then ignored.
# - With every value set, with the image and a credential alone, and as a part of
#   another chart, it renders a ConfigMap, a Deployment, a PersistentVolumeClaim and
#   a Service and nothing else: so no Secret, above all. The Service is of the type
#   `ClusterIP`.
# - With the image alone, so with the chart's own default of `settings`, and with an
#   empty `settings.access`, it is refused, with Helm's words for what is missing: a
#   server in production would believe no one, and would not start.
# - The Deployment's strategy is `Recreate`, the claim's one access mode is
#   `ReadWriteOnce`, and the claim carries `helm.sh/resource-policy: keep`: so a
#   rollout stops the pod before the next one starts, one node mounts the store, and
#   an uninstall leaves it. A class of the name `true` is written as that text, and
#   not read as YAML's boolean.
# - Rendered with two lists of credentials, and with another setting changed, the
#   Deployment carries the settings' checksum each time, and it differs from the first:
#   so a pod whose settings change is started again.
# - With every value set, the ConfigMap's `settings.toml` is, byte for byte,
#   `crates/hosts/kinegraph/tests/kinegraph/chart.toml`, which the server's test
#   `settings::the_chart_s_settings_are_read_and_pass` reads as the program reads
#   its settings: so the settings that the chart writes with those values are
#   ones that the server takes as it starts.
# - A whole number of the settings is written as one, and never as `8.0`, which the
#   server does not take where a setting is a whole number: one that a values' file
#   gives, inside a list, and one that `--set` gives, each of whose digits is kept. One
#   that Helm has rounded, as it does from 2^53 on, is refused below zero too.
# - Each of the two containers mounts each Secret that `secrets` lists, read-only, where
#   the settings name its files, and from the volume that holds that Secret.
# - A credential's `name`, `space` and `role` are written in the schema as the
#   program writes a space and a role, in `$defs` of what `whoami` answers. The
#   chart `ci/words/`, which no one installs, reads both schemas and says where
#   they differ.
# - The schema of `settings` is the program's own schema of its settings,
#   `contracts/schemas/settings.v1.json`, word for word, less `mode`, `listen` and the
#   table `store`, which are the pod's own. The chart `ci/settings/`, which no one
#   installs, reads both and says where they differ. Each of these settings that takes a
#   path is refused where it names a file of a Secret that `secrets` does not list.
# - Each file of `ci/refused/`, laid over those values, is refused with the words
#   that its line "Helm says" gives, so that it is refused for its own fault.
#
# What the running pod is held to is in `ci/pod.jq`, and what a rollout is held to in
# `ci/rollout.jq`, which `ci/rollout.sh` runs.
set -euo pipefail

chart=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$chart/../.." && pwd)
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
  if [ "$kinds" != "ConfigMap Deployment PersistentVolumeClaim Service" ]; then
    finding templates/ "with $how, the chart renders '$kinds', and it renders a ConfigMap, a Deployment, a PersistentVolumeClaim and a Service alone"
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
# production does not start with no one to believe, so a credential is given.
image=(--set "image.digest=sha256:$(printf '%064d' 0)")
credential=(
  --set "settings.access.credentials[0].name=ci" --set "settings.access.credentials[0].role=viewer"
  --set "settings.access.credentials[0].space=*" --set "settings.access.credentials[0].sha256=$(printf '%064d' 0)"
)
renders "every value set" --values "$values"
renders "the image and a credential alone" "${image[@]}" "${credential[@]}" --set image.repository=registry.example:5000/a__b/c--d.e
renders "the values that Helm gives a part of another chart" --values "$values" --set global.any=thing

# Holds that with the image and the other arguments, as $1 says, the chart is refused
# with each line of $2.
believes_no_one() {
  local how=$1 lines=$2 said words
  shift 2
  if said=$(helm template kinegraph "$chart" "${image[@]}" --set image.repository=registry.example/kinegraph "$@" 2>&1); then
    finding values.schema.json "with $how, the chart takes a server that would believe no one"
    return
  fi
  while read -r words; do
    if [[ $said != *"$words"* ]]; then
      finding values.schema.json "with $how, the chart is refused, and not with '$words': ${said//$'\n'/ }"
    fi
  done <<< "$lines"
}
believes_no_one "the image alone" "at '/settings': missing property 'access'"
believes_no_one "the image and an empty 'settings.access' alone" "at '/settings/access': missing property 'credentials'
at '/settings/access': missing property 'identity_providers'" --set-json 'settings={"access":{}}'

deployment=$(helm template kinegraph "$chart" --values "$values" --show-only templates/deployment.yaml)
claim=$(helm template kinegraph "$chart" --values "$values" --show-only templates/persistentvolumeclaim.yaml)
strategy=$(sed -n '/^  strategy:$/,/^  [^ ]/s/^    type: //p' <<< "$deployment")
if [ "$strategy" != Recreate ]; then
  finding templates/deployment.yaml "the Deployment's strategy is '$strategy', and not 'Recreate', so a rollout can start a pod beside the one that stops"
fi
modes=$(sed -n '/^  accessModes:$/,/^  [^ ]/s/^    - //p' <<< "$claim" | xargs)
if [ "$modes" != ReadWriteOnce ]; then
  finding templates/persistentvolumeclaim.yaml "the claim's access modes are '$modes', and not 'ReadWriteOnce' alone"
fi
if ! helm template kinegraph "$chart" --values "$values" --set-string store.volume.storageClassName=true \
  --show-only templates/persistentvolumeclaim.yaml | grep --quiet --line-regexp '  storageClassName: "true"'; then
  finding templates/persistentvolumeclaim.yaml "a storage class named 'true' is not written as that text"
fi
if ! grep --quiet --line-regexp '    helm.sh/resource-policy: keep' <<< "$claim"; then
  finding templates/persistentvolumeclaim.yaml "the claim does not carry 'helm.sh/resource-policy: keep', so an uninstall removes the store"
fi

# The settings' checksum, as the Deployment carries it, with the other arguments.
checksum() {
  helm template kinegraph "$chart" --values "$values" "${credential[@]}" "$@" |
    sed -n 's/^ *checksum\/settings: //p'
}
first=$(checksum)
second=$(checksum --set "settings.access.credentials[0].name=another")
if [ -z "$first" ] || [ -z "$second" ]; then
  finding templates/deployment.yaml "the Deployment carries no 'checksum/settings'"
elif [ "$first" = "$second" ]; then
  finding templates/deployment.yaml "two lists of credentials give one 'checksum/settings', so a pod whose settings change is not started again"
fi
if [ "$(checksum --set settings.runner.temporal.namespace=another)" = "$first" ]; then
  finding templates/deployment.yaml "two values of 'settings.runner.temporal.namespace' give one 'checksum/settings', so a pod whose settings change is not started again"
fi

# The settings that the ConfigMap writes, with every value set: its lines under
# `settings.toml`, each without the block's indent.
settings=$(helm template kinegraph "$chart" --values "$values" --show-only templates/configmap.yaml |
  sed -n '/^  settings\.toml: |$/,/^ \{0,3\}[^ ]/{/^    /{s/^    //;p;};/^$/p;}')
read_by_tests=crates/hosts/kinegraph/tests/kinegraph/chart.toml
if ! cmp -s <(printf '%s\n' "$settings") "$root/$read_by_tests"; then
  # The first line that differs, where "(none)" is a line past the end. Where
  # every line is alike, the file's last line is not ended by a newline.
  line=0
  while true; do
    line=$((line + 1))
    IFS= read -r written <&3 || written="(none)"
    IFS= read -r read <&4 || [ -n "$read" ] || read="(none)"
    if [ "$written" != "$read" ] || [ "$written" = "(none)" ]; then
      break
    fi
  done 3< <(printf '%s\n' "$settings") 4< "$root/$read_by_tests"
  if [ "$written" = "$read" ]; then
    finding templates/configmap.yaml "its settings.toml, with every value set, is not $read_by_tests, which the server's tests read: the file's last line is not ended by a newline"
  else
    finding templates/configmap.yaml "its settings.toml, with every value set, is not $read_by_tests, which the server's tests read: line $line is '$written' here and '$read' there"
  fi
fi

# Each whole number, given by the values' file inside a list, and by `--set`: this one
# is 2^53 and one more, which a fraction's type does not hold.
numbers=$(helm template kinegraph "$chart" --values "$values" \
  --set 'settings.access.identity_providers[0].required.level=9007199254740993' --show-only templates/configmap.yaml)
for number in "tier = 8" "level = 9007199254740993"; do
  if ! grep --quiet --extended-regexp "^ *$number$" <<< "$numbers"; then
    finding templates/_helpers.tpl "its settings.toml does not write a whole number as '$number'"
  fi
done

# `--set-json` gives a number of the type that a values' file does. `ci/refused/` holds
# the same of a number above zero.
if said=$(helm template kinegraph "$chart" --values "$values" \
  --set-json 'settings.access.identity_providers[0].required.level=-9007199254740992' 2>&1); then
  finding templates/_helpers.tpl "the chart takes -2^53, which Helm may have rounded"
elif [[ $said != *"required.level is a whole number of 2^53"* ]]; then
  finding templates/_helpers.tpl "-2^53 is refused, and not since Helm may have rounded it: ${said//$'\n'/ }"
fi

# Each Secret's own volume, mounted read-only by `migrate` and by the server, and no other
# volume mounted at its path. A mount and its volume share a name, and stand here on one
# line.
flat=$(tr -s ' \n' ' ' <<< "$deployment")
at=0
for name in the-secret the.second; do
  mount="- name: secret-$at mountPath: /etc/kinegraph/secrets/$name readOnly: true"
  mounts=$(grep --only-matching --fixed-strings -e "$mount " -e " mountPath: /etc/kinegraph/secrets/$name " <<< "$flat" || true)
  if [ "$mounts" != "$mount "$'\n'"$mount " ] || [[ $flat != *" - name: secret-$at secret: secretName: \"$name\" "* ]]; then
    finding templates/deployment.yaml "the Secret '$name' is not mounted read-only from its own volume at /etc/kinegraph/secrets/$name by each of the two containers"
  fi
  at=$((at + 1))
done

if ! said=$(helm template words "$chart/ci/words" --set-file "program=$root/contracts/schemas/whoami.v1.json" \
  --set-file "chart=$chart/values.schema.json" 2>&1); then
  finding ci/words/ "the program's words and the chart's are not compared: ${said//$'\n'/ }"
fi
while read -r differs; do
  finding values.schema.json "$differs"
done < <(sed -n 's/^# differs: //p' <<< "$said")

if ! said=$(helm template settings "$chart/ci/settings" --set-file "program=$root/contracts/schemas/settings.v1.json" \
  --set-file "chart=$chart/values.schema.json" 2>&1); then
  finding ci/settings/ "the program's settings and the chart's are not compared: ${said//$'\n'/ }"
fi
while read -r differs; do
  finding values.schema.json "$differs"
done < <(sed -n 's/^# differs: //p' <<< "$said")
files=$(sed -n 's/^# file: //p' <<< "$said")
if [ -z "$files" ]; then
  finding ci/settings/ "no setting that the chart takes is one that takes a path, so none is held to name a file of a Secret"
fi
for setting in $files; do
  if said=$(helm template kinegraph "$chart" --values "$values" --set "settings.$setting=/etc/kinegraph/secrets/another-secret/a-file" 2>&1); then
    finding templates/_helpers.tpl "the chart takes for 'settings.$setting' a file of a Secret that the pod does not mount"
  elif [[ $said != *"settings.$setting names no file of a Secret"* ]]; then
    finding templates/_helpers.tpl "a file for 'settings.$setting' is refused, and not since no Secret holds it: ${said//$'\n'/ }"
  fi
done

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
