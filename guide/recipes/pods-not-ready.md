# 상태는 Running인데 준비가 안 된 Pod 전부 찾기

## 문제

Pod의 phase가 `Running`이어도 요청을 받을 준비가 안 됐을 수 있습니다. [Kubernetes 문서](https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle/#pod-phase)에서 `Running`은 컨테이너가 모두 만들어졌고 하나 이상이 실행 중이거나 시작 또는 재시작 중이라는 뜻입니다. 준비 여부는 `Ready` condition에 따로 표시됩니다. 기본 설정에서 `Ready`가 아닌 Pod은 Service가 요청을 보내는 대상에서 빠집니다.

## 준비

- `jq`가 필요합니다.
- `kubectl get pods -A -o json > pods.json`으로 Pod 목록을 저장합니다. `-A`를 빼면 현재 namespace의 Pod만 저장됩니다. 한 namespace만 보려면 `-A` 대신 `-n <namespace>`를 씁니다.

## 입력

아래 명령은 `INPUT`에 지정한 폴더에서 `pods.json`을 읽습니다. `pods.json`이 현재 폴더에 있으면 `export INPUT=.`을 먼저 실행합니다.

## 실행 방법

다음 세 가지를 모두 만족하는 Pod을 출력합니다.

- phase가 `Running`입니다.
- 삭제 중이 아닙니다. 삭제 중인 Pod에는 `metadata.deletionTimestamp`가 있고, `kubectl get pods`의 STATUS에 `Terminating` 같은 값이 나옵니다.
- `Ready` condition이 `True`가 아닙니다.

`-s` 옵션과 jq 식의 첫 줄은 입력이 Pod 목록 JSON 하나인지 확인합니다. 빈 파일이면 에러를 냅니다.

```bash
jq -rs 'if length != 1 or (.[0].items | type) != "array" then error("Pod 목록 JSON이 아닙니다") else .[0].items[] end
  | select(.status.phase == "Running" and .metadata.deletionTimestamp == null)
  | select(any(.status.conditions[]?; .type == "Ready" and .status == "True") | not)
  | "\(.metadata.namespace)/\(.metadata.name)"' "$INPUT/pods.json"
```

## 결과 예시

`namespace/이름`이 한 줄에 하나씩 나옵니다. 아래는 테스트 데이터의 결과입니다.

```text
batch/report-0
batch/sync-0
shop/cart-0
shop/pay-0
shop/search-0
staging/web-0
```

## 결과 확인

`kubectl describe pod <이름> -n <namespace>`를 실행해 `Conditions`의 `Ready`가 `True`가 아닌지 봅니다. 왜 준비가 안 됐는지는 같은 출력의 컨테이너 상태와 `Events`에서 확인합니다. 아무것도 출력되지 않았으면 `pods.json`을 저장한 클러스터와 namespace가 맞는지 확인합니다. 저장한 뒤에 바뀐 상태는 결과에 반영되지 않습니다.

## 이렇게 하면 틀립니다

- **phase가 `Running`이 아닌 Pod만 찾기**: 찾으려는 Pod은 모두 `Running`이라서 하나도 나오지 않고, 끝난 Job처럼 상관없는 Pod만 나옵니다.
- **`containerStatuses`의 `ready`가 false인 컨테이너만 찾기**: 세 가지를 놓칩니다. `initContainers`에 `restartPolicy: Always`로 넣은 sidecar의 상태는 `containerStatuses`가 아니라 `initContainerStatuses`에 있습니다. [readiness gate](https://kubernetes.io/docs/concepts/workloads/pods/pod-lifecycle/#pod-readiness-gate)가 `False`이면 컨테이너가 모두 ready여도 Pod은 `Ready`가 아닙니다. 노드와 연결이 끊기면 `Ready` condition은 `False`가 되지만 컨테이너의 `ready`는 `true`로 남을 수 있습니다. 반대로 삭제 중인 Pod은 섞여 나옵니다.
- **`Running`인 Pod에서 `Ready` condition만 보기**: 삭제 중인 Pod이 섞입니다. 빈 파일을 받으면 아무것도 출력하지 않고 exit code 0으로 끝납니다. `kubectl`이 실패해도 `>`로 만든 파일은 빈 채로 남으므로, 준비가 안 된 Pod이 없다고 잘못 읽을 수 있습니다.

## 한계

- 직접 만든 가짜 JSON으로 테스트했습니다. 실제 클러스터의 출력과 `kubectl` 명령 자체는 테스트하지 않았습니다.
- 삭제 중인 Pod은 결과에서 뺍니다. 오래 `Terminating`에 멈춘 Pod은 따로 찾아야 합니다.
- 노드와 연결이 오래 끊기면 [기본 설정에서 5분 뒤에 eviction이 시작됩니다](https://kubernetes.io/docs/concepts/architecture/nodes/#node-controller). 그 뒤 삭제 중이 된 Pod은 이 명령의 결과에서 빠지므로 `kubectl get nodes`로 노드 상태도 확인합니다. 테스트한 노드 케이스는 삭제가 시작되기 전 상태입니다.
- `Ready` condition이 `Unknown`이거나 없는 Pod은 테스트하지 않았습니다. 명령은 이런 `Running` Pod도 출력하게 되어 있습니다.
- `Pending`, `Failed`, `Unknown` phase의 Pod은 찾지 않습니다.
- 작은 파일로 테스트해서 시간과 메모리는 측정하지 않았습니다.

## 테스트 결과

아래 테스트 결과에서 위 명령의 이름은 `ready-checked`입니다. 나머지는 비교하려고 함께 테스트한 방법입니다.

<!-- efg eval=pods-not-ready -->
**[검증 단계](../../README.md#검증-단계) L2** (최고 L3): 통과 기준을 정해 놓고 케이스마다 3번 이상 실행했고, 모든 케이스가 통과했습니다.

### 테스트 케이스

케이스마다 3번씩 실행해 출력을 정답과 비교했습니다. 한 번이라도 틀리면 실패입니다.

- 여러 상태가 섞인 목록 (CrashLoopBackOff, probe 실패, 끝난 Job, Pending 포함)
- sidecar만 준비가 안 된 Pod (initContainers에 restartPolicy Always)
- readiness gate 때문에 준비가 안 된 Pod (컨테이너는 모두 ready)
- 연결이 끊긴 노드의 Pod (컨테이너의 ready는 true로 남음)
- 삭제 중인 Pod이 있는 목록 (삭제 중인 Pod은 정답이 아님)
- 모두 준비된 목록 (0건이 정답)
- 빈 파일 (kubectl이 실패하고 남은 파일): 에러가 나야 정상
- 저장하다 끊긴 파일: 에러가 나야 정상

### 통과한 방법

- `ready-checked`: `Ready` condition을 보고, 삭제 중인 Pod은 빼고, 입력이 Pod 목록 JSON 하나인지 확인합니다.

### 테스트 환경

실행한 명령과 도구 버전은 테스트 기록에 있습니다.

**macOS 27.2.1 · Apple M5** · 2026-12-30 · [테스트 기록](../../evidence/pods-not-ready-20261230T055350Z/report.md)

**Debian GNU/Linux 13 · AMD Ryzen 7 H 255 w/ Radeon 780M Graphics** · 2026-12-30 · [테스트 기록](../../evidence/pods-not-ready-20261230T055231Z/report.md)

### 실패한 방법

- `phase-only`: phase가 Running이 아닌 Pod을 고릅니다.
  - 여러 상태가 섞인 목록: 정답 6건 중 6건이 빠졌고 관계없는 3건이 섞였습니다 (exit code 0)
  - sidecar만 준비가 안 된 Pod: 정답 1건이 하나도 나오지 않았습니다 (exit code 0)
  - readiness gate 때문에 준비가 안 된 Pod: 정답 1건이 하나도 나오지 않았습니다 (exit code 0)
  - 연결이 끊긴 노드의 Pod: 정답 2건이 하나도 나오지 않았습니다 (exit code 0)
  - 삭제 중인 Pod이 있는 목록: 정답 1건이 하나도 나오지 않았습니다 (exit code 0)
  - 모두 준비된 목록: 0건이어야 하는데 2건이 나왔습니다 (exit code 0)
  - 빈 파일: 에러가 나야 하는데 나지 않았습니다 (exit code 0)
- `container-ready`: Running인 Pod 중 `containerStatuses`에 `ready`가 false인 컨테이너가 있는 것을 고릅니다.
  - sidecar만 준비가 안 된 Pod: 정답 1건이 하나도 나오지 않았습니다 (exit code 0)
  - readiness gate 때문에 준비가 안 된 Pod: 정답 1건이 하나도 나오지 않았습니다 (exit code 0)
  - 연결이 끊긴 노드의 Pod: 정답 2건이 하나도 나오지 않았습니다 (exit code 0)
  - 삭제 중인 Pod이 있는 목록: 정답 1건은 모두 나왔지만 관계없는 1건이 섞였습니다 (exit code 0)
  - 빈 파일: 에러가 나야 하는데 나지 않았습니다 (exit code 0)
- `ready-condition`: Running인 Pod 중 `Ready` condition이 True가 아닌 것을 고릅니다.
  - 삭제 중인 Pod이 있는 목록: 정답 1건은 모두 나왔지만 관계없는 2건이 섞였습니다 (exit code 0)
  - 빈 파일: 에러가 나야 하는데 나지 않았습니다 (exit code 0)
<!-- /efg -->
