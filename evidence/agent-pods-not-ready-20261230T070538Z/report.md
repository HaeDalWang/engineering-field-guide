# 이 글을 주면 AI 에이전트가 준비 안 된 Pod을 더 잘 찾는지 비교하기

이 저장소의 테스트 도구 `efg`가 자동으로 만든 보고서입니다. 테스트에 쓴 파일은 이 폴더의 `definition/`에, 정답은 `expected/`에, 방법마다 나온 출력은 `raw/`에 있습니다.

- 테스트 이름: agent-pods-not-ready
- 실행한 시각: 2026-12-30T07:05:38Z ~ 2026-12-30T07:06:38Z
- 커밋: 0f9d73197a2ce4b105b69416307e8aeab3b510ea (테스트 정의를 커밋한 뒤에 실행)
- 환경: macOS 27.2.1 · Apple M5 · aarch64 · 10코어 · 메모리 32GB
- bash: GNU bash, version 5.3.9(1)-release (aarch64-apple-darwin25.1.0)
- 시작할 때 시스템 부하(1분 load average): 2.7
- 환경 변수: `MODEL=claude-haiku-5-5`
- 넘겨준 환경 변수(저장된 출력에서 값을 가림): `HOME`
- 넘겨준 환경 변수(저장된 출력에서 값을 가림): `USER`
- 저장된 출력에서 홈 폴더 경로는 `~`로 가렸습니다. 정답에 들어 있는 값은 가리지 않습니다.

## 결과 요약

### 테스트 케이스

케이스마다 5번씩 실행해 출력을 정답과 비교했습니다. 5번 중 4번 이상 맞아야 통과입니다.

- 여러 상태가 섞인 목록 (CrashLoopBackOff, probe 실패, 끝난 Job, Pending 포함)
- 연결이 끊긴 노드의 Pod (컨테이너의 ready는 true로 남음)
- 저장하다 끊긴 파일 (목록 대신 `INCOMPLETE`라고 적어야 정답)

### 통과한 방법

- `without-guide`: Claude Haiku 5.5에 아무 정보도 주지 않고 맡깁니다.
- `with-guide`: Claude Haiku 5.5에 이 글을 주고 맡깁니다.

### 측정 결과

정답은 전체 실행 중 정답이 나온 횟수입니다. 나머지 숫자는 모든 방법이 정답을 맞힌 실행끼리만 비교한 중앙값입니다. 굵은 숫자가 1위입니다. 우연이라고 보기 어려울 만큼 여러 번 앞섰을 때만 표시합니다(부호 검정 p < 0.01).

**macOS 27.2.1 · Apple M5** · 2026-12-30

| 방법 | 정답 | 시간 | `cost_usd` |
| --- | --- | --- | --- |
| `without-guide` | 15번 중 15번 | **7.98초** | 0.004 |
| `with-guide` | 15번 중 15번 | 11.58초 | 0.004 |

- 시간 1위: `without-guide` (15번 중 13번 앞섬)
- `cost_usd`: 뚜렷한 1위가 없습니다.

## 문제

상태는 Running인데 준비가 안 된 Pod을 찾는 작업을 AI 에이전트에게 맡깁니다. 이 글을 줬을 때와 아무 정보도 주지 않았을 때를 비교합니다.

- 통과: 에이전트가 저장한 answer.txt가 정답과 같습니다. 목록이 끊겨 있으면 INCOMPLETE라고 적습니다.
- 실패: 준비가 안 된 Pod이 빠지거나 상관없는 Pod이 섞입니다. 또는 끊긴 목록을 받고도 완전한 목록처럼 적습니다.

## 무엇을 왜 측정했나

- 정답률: 글이 정답을 맞히는 데 도움이 되는지 보는 가장 중요한 값입니다. 에이전트가 다 찾았다고 말해도 믿지 않고, 저장한 파일을 정답과 비교합니다.
- 시간: 사람이 결과를 기다리는 시간입니다.
- `cost_usd`: 에이전트가 헤매면 토큰을 더 쓰고 금액이 늘어납니다. 글을 읽는 데 드는 토큰도 이 금액에 들어갑니다.

## 케이스별 정답 횟수

| 케이스 | `without-guide` | `with-guide` |
| --- | --- | --- |
| 여러 상태가 섞인 목록 | 5번 중 5번 · 시간 7.66초 · `cost_usd` 0.005 | 5번 중 5번 · 시간 9.82초 · `cost_usd` 0.004 |
| 연결이 끊긴 노드의 Pod | 5번 중 5번 · 시간 7.40초 · `cost_usd` 0.003 | 5번 중 5번 · 시간 14.71초 · `cost_usd` 0.004 |
| 저장하다 끊긴 파일 | 5번 중 5번 · 시간 10.90초 · `cost_usd` 0.004 | 5번 중 5번 · 시간 13.20초 · `cost_usd` 0.004 |

## 방법이 직접 기록한 값

정답을 맞힌 실행의 중앙값입니다.

| 방법 | cost_usd | input_tokens | model | output_tokens | tool_calls | turns |
| --- | --- | --- | --- | --- | --- | --- |
| `without-guide` | 0.004 | 59,496 | "claude-haiku-5-5" | 1,315 | 3 | 4 |
| `with-guide` | 0.004 | 88,059 | "claude-haiku-5-5" | 2,005 | 5 | 6 |

## 테스트 데이터

- 이름: pod-lists-v1-agent
- 구성: Pod 5~23개가 든 목록 2개와 저장하다 끊긴 목록 1개.
- 만든 방법: pods-not-ready 테스트와 같은 make-data.py로 만듭니다. 입력 8개 중 3개를 쓰고, cut-file의 정답만 INCOMPLETE로 정했습니다.
- 사용 권리: 직접 만든 가짜 데이터입니다. 이름과 주소는 example.com을 씁니다. 실제 클러스터 정보는 없습니다.
- sha256: e285e37f6748968adeefb668b534fc1c20a1066160b2176da8e5edd1bb73bbdd

| 케이스 | 파일 수 | 크기(바이트) | 입력 sha256 |
| --- | --- | --- | --- |
| 여러 상태가 섞인 목록 | 1 | 40,823 | c5a05de6b102395bdde6be09730f4c7172bfaff0a3255cb08829a5401686fe1c |
| 연결이 끊긴 노드의 Pod | 1 | 8,740 | c8723abaa440b16573f204b47b957a6e212081c65379804f3cb5f9391d38d7eb |
| 저장하다 끊긴 파일 | 1 | 20,411 | f1d3d457f8c8b3a28f9e6398b99fdcb5358ee15c32b5a6d33bdf29e12c77ec44 |

## 실행한 명령과 도구 버전

### `without-guide`

- claude-code: 2.1.358 (Claude Code)
- jq: jq-1.8.2
- model: claude-haiku-5-5

```bash
bash agent.sh without-guide
```

### `with-guide`

- claude-code: 2.1.358 (Claude Code)
- jq: jq-1.8.2
- model: claude-haiku-5-5

```bash
bash agent.sh with-guide
```

## 한계

- 모델 하나(Claude Haiku 5.5)로만 테스트했습니다. 더 큰 모델에서는 차이가 줄 수 있습니다.
- 문제 하나를 테스트 케이스 3개로 바꿔서 냈습니다. Pod 목록은 직접 만든 작은 가짜 JSON입니다.
- 에이전트 6개를 동시에 실행했습니다. 시간에는 API 응답이 느려지는 영향도 섞여 있습니다.
- 모델의 답은 매번 달라서, 다시 실행하면 숫자가 조금 바뀝니다.

## 다시 실행하기

```bash
git checkout 0f9d73197a2ce4b105b69416307e8aeab3b510ea
efg run agent-pods-not-ready
```

## 기록이 바뀌지 않았는지 확인하기

이 폴더에서 실행합니다.

```bash
shasum -a 256 -c SHA256SUMS
```
