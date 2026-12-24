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

{{- /* What each container of the pod has alike: its security, the settings that it
reads, the store's volume, a writable `/tmp`, and its resources. The settings name
the store's file, `/data/kinegraph/store.db`, which is on the volume. */ -}}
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
{{- with .Values.resources }}
resources:
  {{- toYaml . | nindent 2 }}
{{- end }}
{{- end -}}
