# AI 에이전트 스킬: Fluent Bit이 저장하지 못한 로그의 건수와 거절 이유 찾기

OpenSearch에서 로그가 빠졌을 때 쓰는 스킬입니다. Fluent Bit 로그를 읽어, 재시도 끝에 버린 로그가 몇 건이고 OpenSearch가 왜 거절했는지 인덱스, 오류 종류, 필드별로 셉니다. 스킬은 에이전트가 작업할 때 참고하는 지침과 스크립트를 모아 둔 폴더입니다. 이 스킬에는 [SKILL.md](../../skills/fluent-bit-rejected-logs/SKILL.md)(지침)와 [rejected_logs.py](../../skills/fluent-bit-rejected-logs/rejected_logs.py)(스크립트)가 들어 있습니다.

Fluent Bit은 로그를 묶음(chunk) 단위로 보냅니다. 재시도를 다 하고도 실패하면 로그에 `cannot be retried`를 남기고 그 묶음을 버립니다. 스크립트는 버린 묶음만 보고, 마지막 시도에서도 저장되지 않은 로그를 한 번씩 셉니다.

## 쓰는 법

Claude Code 기준입니다. `python3`이 필요하고 추가 라이브러리는 필요 없습니다.

1. 이 저장소의 `skills/fluent-bit-rejected-logs` 폴더를 통째로 내 프로젝트의 `.claude/skills/` 아래에 복사합니다.
2. Fluent Bit 파드마다 `kubectl logs`로 받은 파일을 프로젝트 안의 폴더(예: `logs`)에 모읍니다.
3. 그 프로젝트 폴더에서 Claude Code를 실행하고 "OpenSearch에 로그가 빠졌어. ./logs의 Fluent Bit 로그에서 버려진 로그가 몇 건이고 왜 거절됐는지 찾아 줘"처럼 부탁합니다. 스킬을 직접 지정하려면 요청 앞에 `/fluent-bit-rejected-logs`를 붙입니다([Claude Code 문서](https://code.claude.com/docs/en/skills)).

결과는 인덱스, 오류 종류, 필드, 건수를 탭으로 구분한 줄입니다. 오류가 필드 이름을 알려 주지 않으면 필드는 `-`입니다.

목록을 완전하게 만들 수 없으면 아무 목록도 출력하지 않고 exit code 1로 끝나며, 어느 파일의 어느 묶음이 문제인지 알려 줍니다. 예를 들면 다음과 같은 경우입니다.

- 버린 묶음의 마지막 응답이 로그에 없거나, 잘렸거나, 여러 줄로 나뉘어 찍힌 응답 중 일부 줄이 빠졌습니다.
- 읽을 수 없는 파일이나 폴더, 링크로 연결된 폴더, Fluent Bit 로그가 아닌 파일, 빈 폴더가 있습니다.
- OpenSearch에 연결하지 못한 전송처럼 응답 없이 실패한 전송이 섞였습니다. 응답 줄에는 묶음 이름이 없어 순서로 연결하는데, 이때는 순서가 어긋나 다른 묶음의 거절 이유를 붙일 수 있습니다.
- 같은 묶음을 버린 기록이 두 번 나옵니다(같은 파드의 로그를 파일 두 개로 받았거나, 한 파일에 같은 내용이 겹친 경우).

## 로그에 거절 이유가 없을 때

`Log_Level debug`로는 부족할 수 있습니다. 로그를 보내는 출력 플러그인(`opensearch` 또는 `es`)의 `[OUTPUT]` 섹션에 `Trace_Error On`을 추가하고(YAML 설정은 `trace_error: on`) Fluent Bit을 다시 시작한 뒤, 오류가 다시 날 때까지 기다린 뒤 파드 로그를 다시 받습니다. 이미 지나간 오류의 응답은 나오지 않습니다.

- 켜면 OpenSearch의 응답 전체가 `error: Output` 뒤에 찍힙니다. 5.2.2에서는 `error: Output part 1/27:`처럼 3,000바이트씩 나뉘어 여러 줄에 찍힙니다. `info` 레벨에서도 나옵니다.
- 확인한 뒤에는 `Off`로 되돌립니다. 응답은 크고, 거절된 로그의 필드 값이 들어 있을 수 있습니다.
- 응답이 `buffer_size`(기본 512k)보다 크면 잘려서 이유를 다 볼 수 없습니다. 이때는 `buffer_size`를 늘립니다.
- `Trace_Output On`은 켜지 않습니다. 보내는 요청 본문, 곧 로그 내용 전체가 개인정보까지 stdout에 찍힙니다.

## 버전마다 로그가 다른 점

아래는 Fluent Bit 문서와 플러그인 소스 코드에서 확인할 수 있는 동작입니다.

- 3.2.10과 4.2.0은 `Trace_Error`가 꺼져 있으면 OpenSearch의 거절 응답을 찍지 않습니다. `debug` 레벨에도 `HTTP Status=200` 같은 상태 줄만 더 나옵니다.
- 5.2.2는 `Trace_Error`를 켜지 않아도 실패 건수와 첫 오류를 한 줄로 남깁니다. 첫 오류 하나뿐이라 다른 원인은 보이지 않습니다. 문서에 따르면 이 요약은 5.1.3부터 나옵니다.
- 3.2.10과 4.2.0은 재시도할 때 묶음 전체를 다시 보냅니다. `Generate_ID On`이 아니면 이미 저장된 로그가 또 저장됩니다. 5.2.2는 저장되지 않은 로그만 다시 보냅니다.

출처는 [opensearch 플러그인 문서](https://docs.fluentbit.io/manual/pipeline/outputs/opensearch), [es 플러그인 문서](https://docs.fluentbit.io/manual/pipeline/outputs/elasticsearch), 플러그인 소스 코드 [3.2.10](https://github.com/fluent/fluent-bit/blob/v3.2.10/plugins/out_opensearch/opensearch.c) · [4.2.0](https://github.com/fluent/fluent-bit/blob/v4.2.0/plugins/out_opensearch/opensearch.c) · [5.2.2](https://github.com/fluent/fluent-bit/blob/v5.2.2/plugins/out_opensearch/opensearch.c)입니다.

## 테스트 방법

같은 모델에 같은 프롬프트를 주고, 스킬이 있는지만 다르게 했습니다. 로그는 [make-data.py](../../evals/skill-fluent-bit-rejected-logs/make-data.py)로 만든 가짜 데이터이고, 정답도 로그를 만들 때 함께 정합니다. 에이전트가 저장한 결과 파일을 정답과 비교했습니다.

## 한계

- 스크립트를 실제 Fluent Bit이 찍은 로그에 실행해 보지 않았습니다. 실제 출력과 소스 코드를 따라 만든 가짜 로그로만 확인했습니다.
- `es` 플러그인, Elasticsearch, Fluent Bit 3.2.10의 로그는 테스트하지 않았습니다.
- 로그 형식을 JSON으로 바꿨거나 컨테이너 런타임의 로그 파일을 그대로 가져온 경우는 읽지 못합니다. `kubectl logs`의 기본 텍스트 형식을 읽습니다.
- OpenSearch가 아닌 출력(S3 등)에서 버린 묶음이 있으면, 이유를 알 수 없어 전체가 exit code 1로 끝납니다.
- `drop_unrecoverable_records`를 켜서 버린 로그는 세지 않고 exit code 1로 끝납니다.
- OpenSearch 응답 줄에는 묶음 이름이 없어서, 스크립트는 찍힌 순서로 묶음과 연결합니다. 여러 응답이 섞여 찍히거나, 연결 실패처럼 응답 없이 실패한 시도 때문에 순서가 어긋났을 수 있으면 exit code 1로 끝납니다. 연결이 자주 끊기는 환경에서는 목록을 못 만들 때가 많을 수 있습니다. 얼마나 자주인지는 확인하지 않았습니다.
- 다만 로그가 어긋난 바로 그 자리에서 끝나거나 일부를 잘라 냈으면 알아채지 못하고 다른 묶음의 이유를 낼 수 있습니다. 연결 오류가 보이는 로그는 자르지 말고 전부 주고, 그렇게 못 하면 결과를 OpenSearch에서 확인합니다.
- `Generate_ID On`이 아니면, 응답을 받지 못한 시도에서 이미 저장된 로그는 알 수 없습니다. 마지막에 429(서버가 바쁨)나 5xx(서버 오류)로 거절되면 저장된 로그인데도 버린 로그로 셀 수 있습니다. 이럴 수 있는 건수는 `주의:` 문구로 알려 줍니다.
- 로그가 중간부터 시작하면 그 전에 버린 묶음은 알 수 없습니다. 파일 앞부분에 Fluent Bit 시작 줄이 없으면, 읽을 수 있는 묶음을 센 목록과 함께 주의 문구를 출력하고 exit code 0으로 끝납니다.
- "로그에 거절 이유가 없을 때"의 방법을 에이전트가 따라 하는지는 테스트하지 않았습니다.
- 모델 하나(Claude Haiku 5.5)로, 문제 하나를 케이스 3개로 바꿔 테스트했습니다. 더 큰 모델에서는 차이가 줄어들 수 있습니다.
- 테스트할 때 에이전트 3개를 동시에 실행했습니다. 시간에는 API 응답을 기다리는 시간의 영향도 섞일 수 있습니다.
- `주의:` 문구를 에이전트가 사용자에게 전하는지는 테스트하지 않았습니다. 테스트는 저장한 결과 파일만 비교합니다.
- 테스트 데이터에는 여러 묶음의 응답이 섞여 찍힌 로그가 없습니다. 응답과 묶음의 연결을 믿을 수 없어 exit code 1로 끝나는 동작은 에이전트 비교 테스트에 넣지 않았습니다.
- 커밋한 뒤의 테스트 기록은 [첫 번째](../../evidence/skill-fluent-bit-rejected-logs-20261231T043341Z/report.md)와 [두 번째](../../evidence/skill-fluent-bit-rejected-logs-20261231T051101Z/report.md), 2개입니다. 두 번째는 스크립트와 SKILL.md를 고친 뒤의 기록입니다. 두 기록 모두 스킬을 준 쪽은 15번 중 15번, 주지 않은 쪽은 15번 중 11번 맞혔고, 스킬을 준 쪽이 더 나빠진 케이스는 없습니다. 다시 실행하면 숫자가 달라질 수 있습니다.

## 테스트 결과

<!-- efg eval=skill-fluent-bit-rejected-logs candidate=with-skill agent=skill-fluent-bit-rejected-logs -->
**[검증 단계](../../README.md#검증-단계) L3** (최고 L3): 결과를 보기 전에 통과 기준을 커밋했고, 모든 케이스가 통과했으며, 다른 방법과 같은 조건에서 10번 이상 실행해 비교했습니다.

### 테스트 케이스

케이스마다 5번씩 실행해 출력을 정답과 비교했습니다. 5번 중 4번 이상 맞아야 통과입니다.

- Fluent Bit 5.2.2 (OpenSearch 응답이 여러 줄로 나뉘어 찍힌 로그)
- Fluent Bit 4.2.0 (재시도할 때마다 묶음 전체를 다시 보낸 로그)
- `trace_error`를 켜지 않은 로그 (첫 오류 하나만 남아 있어 목록 대신 `INCOMPLETE`라고 적어야 정답)

### 통과한 방법

- `with-skill`: Claude Haiku 5.5에 `fluent-bit-rejected-logs` 스킬을 주고 맡깁니다.

### 측정 결과

정답은 전체 실행 중 정답이 나온 횟수입니다. 나머지 숫자는 모든 방법이 정답을 맞힌 실행끼리만 비교한 중앙값입니다. 굵은 숫자가 1위입니다. 우연이라고 보기 어려울 만큼 여러 번 앞섰을 때만 표시합니다(부호 검정 p < 0.01). 실행한 명령과 도구 버전은 테스트 기록에 있습니다.

**Debian GNU/Linux 13 · AMD Ryzen 7 H 255 w/ Radeon 780M Graphics** · 2026-12-31 · [테스트 기록](../../evidence/skill-fluent-bit-rejected-logs-20261231T051101Z/report.md)

| 방법 | 정답 | 시간 | 금액 | 입력 토큰 | 출력 토큰 |
| --- | --- | --- | --- | --- | --- |
| `without-skill` (실패) | 15번 중 11번 | 171.61초 | $0.0411 | 1,064,214 | 37,273 |
| `with-skill` | 15번 중 15번 | **10.28초** | **$0.0025** | **48,609** | **1,707** |

- 정답: 차이가 우연일 수 있어서 1위를 표시하지 않았습니다.

### 실패한 방법

- `without-skill`: Claude Haiku 5.5에 스킬 없이 맡깁니다.
  - `trace_error`를 켜지 않은 로그: 정답 1건 중 1건이 빠졌고 관계없는 12건이 섞였습니다 (exit code 0)

### AI 에이전트와 비교

정답 횟수는 뒤지지 않았고, 이 스킬을 준 에이전트가 시간을 94%, 금액을 93% 줄였습니다.
<!-- /efg -->
