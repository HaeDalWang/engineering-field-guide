# 상태는 Running인데 준비가 안 된 Pod 전부 찾기

이 저장소의 테스트 도구 `efg`가 자동으로 만든 보고서입니다. 테스트에 쓴 파일은 이 폴더의 `definition/`에, 정답은 `expected/`에, 방법마다 나온 출력은 `raw/`에 있습니다.

- 테스트 이름: pods-not-ready
- 실행한 시각: 2026-12-30T05:52:31Z ~ 2026-12-30T05:52:31Z
- 커밋: 493b88c60d1068843b126a6c7d5ea5432f336add (테스트 정의를 커밋한 뒤에 실행)
- 환경: Debian GNU/Linux 13 · AMD Ryzen 7 H 255 w/ Radeon 780M Graphics · x86_64 · 2코어 · 메모리 2GB
- bash: GNU bash, version 5.2.37(1)-release (x86_64-pc-linux-gnu)
- 시작할 때 시스템 부하(1분 load average): 0.03
- 저장된 출력에서 홈 폴더 경로는 `~`로 가렸습니다. 정답에 들어 있는 값은 가리지 않습니다.

## 결과 요약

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

**Debian GNU/Linux 13 · AMD Ryzen 7 H 255 w/ Radeon 780M Graphics** · 2026-12-30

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

## 문제

저장해 둔 Pod 목록에서, phase는 Running인데 요청을 받을 준비가 안 된 Pod을 모두 찾습니다.

- 통과: 출력이 정답과 완전히 같습니다. 정답이 없으면 아무것도 출력하지 않습니다.
- 실패: 준비가 안 된 Pod이 빠지거나 상관없는 Pod이 섞입니다. 또는 빈 파일이나 끊긴 파일을 받고도 에러 없이 끝납니다.

## 무엇을 왜 측정했나

- 정답 여부: 하나라도 놓치면 그 Pod은 요청을 받지 못하는 채로 남습니다. 입력이 작아서 시간은 측정하지 않았습니다.

## 케이스별 정답 횟수

| 케이스 | `phase-only` | `container-ready` | `ready-condition` | `ready-checked` |
| --- | --- | --- | --- | --- |
| 여러 상태가 섞인 목록 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |
| sidecar만 준비가 안 된 Pod | 3번 중 0번 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 |
| readiness gate 때문에 준비가 안 된 Pod | 3번 중 0번 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 |
| 연결이 끊긴 노드의 Pod | 3번 중 0번 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 |
| 삭제 중인 Pod이 있는 목록 | 3번 중 0번 | 3번 중 0번 | 3번 중 0번 | 3번 중 3번 |
| 모두 준비된 목록 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |
| 빈 파일 | 3번 중 0번 | 3번 중 0번 | 3번 중 0번 | 3번 중 3번 |
| 저장하다 끊긴 파일 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |

## 테스트 데이터

- 이름: pod-lists-v1
- 구성: Pod 목록 6개(Pod 5~23개), 빈 파일 1개, 저장하다 끊긴 파일 1개. CrashLoopBackOff, readiness probe 실패, sidecar, readiness gate, 연결이 끊긴 노드, 삭제 중인 Pod, 끝난 Job이 들어 있습니다.
- 만든 방법: make-data.py가 만듭니다. 데이터를 만들 때 Pod마다 정답인지도 함께 정합니다. 테스트하는 방법의 출력으로 정답을 만들지 않습니다. 필드와 상태는 Kubernetes 문서와 소스 코드를 따랐습니다.
- 사용 권리: 직접 만든 가짜 데이터입니다. 이름과 주소는 example.com을 씁니다. 실제 클러스터 정보는 없습니다.
- sha256: faa549eaab8f403c0fe6e455c48dff5499c7870034018c58ecf064963ff5e8de

| 케이스 | 파일 수 | 크기(바이트) | 입력 sha256 |
| --- | --- | --- | --- |
| 여러 상태가 섞인 목록 | 1 | 40,823 | c5a05de6b102395bdde6be09730f4c7172bfaff0a3255cb08829a5401686fe1c |
| sidecar만 준비가 안 된 Pod | 1 | 10,336 | 17cdfadbe78a81845e0486caf8d010df5888b9736fd3f65ff71babf9522df844 |
| readiness gate 때문에 준비가 안 된 Pod | 1 | 9,381 | e87ea8b5b7a02b115c7971cb11d6691e7477b12f0473a349bbf8337d477a50d5 |
| 연결이 끊긴 노드의 Pod | 1 | 8,740 | c8723abaa440b16573f204b47b957a6e212081c65379804f3cb5f9391d38d7eb |
| 삭제 중인 Pod이 있는 목록 | 1 | 10,673 | 3ac6ffbb4921d65556e9f869a5b73e2aaa07ced104c4e9921ecdc29981b3b65d |
| 모두 준비된 목록 | 1 | 16,442 | 79895f1d072b694d1c16e4debdd60de739a5b33646e55bc31f73c870d1c6ee22 |
| 빈 파일 | 1 | 0 | 0a4171a0e5ef15b9c99a54688ad7dfb065eb1236f19f9853d47d600da126f2ca |
| 저장하다 끊긴 파일 | 1 | 20,411 | f1d3d457f8c8b3a28f9e6398b99fdcb5358ee15c32b5a6d33bdf29e12c77ec44 |

## 실행한 명령과 도구 버전

### `phase-only`

- jq: jq-1.7

```bash
jq -r '.items[] | select(.status.phase != "Running") | "\(.metadata.namespace)/\(.metadata.name)"' "$INPUT/pods.json"
```

### `container-ready`

- jq: jq-1.7

```bash
jq -r '.items[] | select(.status.phase == "Running")
  | select(any(.status.containerStatuses[]; .ready == false))
  | "\(.metadata.namespace)/\(.metadata.name)"' "$INPUT/pods.json"
```

### `ready-condition`

- jq: jq-1.7

```bash
jq -r '.items[] | select(.status.phase == "Running")
  | select(any(.status.conditions[]; .type == "Ready" and .status != "True"))
  | "\(.metadata.namespace)/\(.metadata.name)"' "$INPUT/pods.json"
```

### `ready-checked`

- jq: jq-1.7

```bash
jq -rs 'if length != 1 or (.[0].items | type) != "array" then error("Pod 목록 JSON이 아닙니다") else .[0].items[] end
  | select(.status.phase == "Running" and .metadata.deletionTimestamp == null)
  | select(any(.status.conditions[]?; .type == "Ready" and .status == "True") | not)
  | "\(.metadata.namespace)/\(.metadata.name)"' "$INPUT/pods.json"
```

## 한계

- Kubernetes 문서와 소스 코드를 보고 직접 만든 가짜 JSON으로 테스트했습니다. 실제 클러스터의 출력은 테스트하지 않았습니다.
- 삭제 중인 Pod(metadata.deletionTimestamp가 있음)은 정답에서 뺐습니다. 끝나지 않고 오래 Terminating인 Pod은 따로 찾아야 합니다.
- Ready condition이 Unknown이거나 아예 없는 Running Pod은 테스트 데이터에 넣지 않았습니다.
- Pending, Failed, Unknown phase의 Pod은 이 테스트의 대상이 아니라서 찾지 않습니다.
- 작은 JSON 파일로 테스트해서 시간과 메모리는 측정하지 않았습니다.

## 다시 실행하기

```bash
git checkout 493b88c60d1068843b126a6c7d5ea5432f336add
efg run pods-not-ready
```

## 기록이 바뀌지 않았는지 확인하기

이 폴더에서 실행합니다.

```bash
shasum -a 256 -c SHA256SUMS
```
