{{- /*
SPDX-License-Identifier: Apache-2.0
*/ -}}

{{- /* The name of the three objects: the release's, with `kinegraph` after it unless
it holds it already. Helm admits a release's name of 53 characters, so the longest
is the 63 that a Service's name may have. */ -}}
{{- define "kinegraph.fullname" -}}
{{- if contains .Chart.Name .Release.Name -}}
{{- .Release.Name -}}
{{- else -}}
{{- printf "%s-%s" .Release.Name .Chart.Name -}}
{{- end -}}
{{- end -}}

{{- define "kinegraph.selector" -}}
app.kubernetes.io/name: {{ .Chart.Name }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "kinegraph.labels" -}}
{{ include "kinegraph.selector" . }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" }}
{{- end -}}

{{- /* The server's settings, as its file writes them: those of the value `settings`,
with the pod's own `mode`, `listen` and `store`, which the schema refuses there. */ -}}
{{- define "kinegraph.settings" -}}
{{- include "kinegraph.files" . -}}
{{- $own := dict "mode" "production" "listen" "0.0.0.0:5463" "store" (dict "kind" "sqlite" "data" "/data/kinegraph/store.db") -}}
{{- $settings := dict "at" "settings" "value" (mustMergeOverwrite (deepCopy .Values.settings) $own) -}}
{{- include "kinegraph.whole" $settings -}}
{{- toToml $settings.value | trimSuffix "\n" -}}
{{- end -}}

{{- /* Writes each whole number that a table of `value` gives a key as one, at any depth
and inside a list. Helm gives a template each number of a values' file as a fraction's
type, which `toToml` writes as `8.0`, and the server takes no fraction where its setting
is a whole number. One from -2^63 to 2^63-1 that `--set` gives is whole already, and the
server's settings hold none past those. From 2^53 on the fraction's type does not hold
every whole number, and Helm has rounded such a number of a values' file to one that it
holds, so the number is refused, by its place `at`. A template gives no value back, so
the tables that the caller holds are changed in place; a number that stands in a list by
itself is left, since no setting takes one. */ -}}
{{- define "kinegraph.whole" -}}
{{- if kindIs "map" .value -}}
{{- range $key, $value := .value -}}
{{- $held := dict "at" (printf "%s.%s" $.at $key) "value" $value -}}
{{- include "kinegraph.whole" $held -}}
{{- $_ := set $.value $key $held.value -}}
{{- end -}}
{{- else if kindIs "slice" .value -}}
{{- range $index, $value := .value -}}
{{- include "kinegraph.whole" (dict "at" (printf "%s[%d]" $.at $index) "value" $value) -}}
{{- end -}}
{{- else if kindIs "float64" .value -}}
{{- if or (ge .value 9007199254740992.0) (le .value -9007199254740992.0) -}}
{{- fail (printf "%s is a whole number of 2^53 (9007199254740992) or more, or as far below zero, and Helm rounds such a number as it reads it from a values' file: give it with `--set`, which keeps the digits of one from -9223372036854775808 to 9223372036854775807. The server's settings hold none past those" .at) -}}
{{- end -}}
{{- if eq .value (float64 (int64 .value)) -}}
{{- $_ := set . "value" (int64 .value) -}}
{{- end -}}
{{- end -}}
{{- end -}}

{{- /* Refuses a setting that names a file and names none of a Secret that the pod
mounts: a name that is mistaken, or the secret's own text in its place, which is never
repeated. The pod has no other file that a setting could name. A path is taken in its
clean form alone, as `clean` gives it: one that `/` ends names a folder, and `dir` reads
it as a file's. */ -}}
{{- define "kinegraph.files" -}}
{{- range $setting := list "runner.temporal.ca" "runner.temporal.api_key_file" -}}
{{- $file := $.Values.settings -}}
{{- range splitList "." $setting -}}
{{- $file = get (default dict $file) . -}}
{{- end -}}
{{- $folder := dir $file -}}
{{- if and $file (not (and (eq $file (clean $file)) (eq (dir $folder) "/etc/kinegraph/secrets") (has (base $folder) $.Values.secrets))) -}}
{{- fail (printf "settings.%s names no file of a Secret that `secrets` lists: write /etc/kinegraph/secrets/<the Secret's name>/<its key>, and never the secret itself" $setting) -}}
{{- end -}}
{{- end -}}
{{- end -}}

{{- /* What each container of the pod has alike: its security, the settings that it
reads, the Secrets that they name files of, the store's volume, a writable `/tmp`, and
its resources. The settings name the store's file, `/data/kinegraph/store.db`, which is
on the volume. */ -}}
{{- define "kinegraph.container" -}}
securityContext:
  allowPrivilegeEscalation: false
  readOnlyRootFilesystem: true
  capabilities:
    drop:
      - ALL
volumeMounts:
  - name: settings
    mountPath: /etc/kinegraph
    readOnly: true
  - name: store
    mountPath: /data
  - name: tmp
    mountPath: /tmp
{{- range $at, $name := .Values.secrets }}
  - name: secret-{{ $at }}
    mountPath: /etc/kinegraph/secrets/{{ $name }}
    readOnly: true
{{- end }}
{{- with .Values.resources }}
resources:
  {{- toYaml . | nindent 2 }}
{{- end }}
{{- end -}}
