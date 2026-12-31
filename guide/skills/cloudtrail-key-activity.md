# AI 에이전트 스킬: CloudTrail 로그에서 액세스 키 사용 이력 추적하기

유출된 AWS 액세스 키로 한 일을 CloudTrail 로그에서 전부 찾아 시간순으로 정리하는 스킬입니다. 스킬은 에이전트가 작업할 때 참고하는 지침과 스크립트를 모아 둔 폴더입니다. 이 스킬에는 [SKILL.md](../../skills/cloudtrail-key-activity/SKILL.md)(지침)와 [find_key.py](../../skills/cloudtrail-key-activity/find_key.py)(스크립트)가 들어 있습니다.

## 쓰는 법

Claude Code 기준입니다. `python3`이 필요하고 추가 라이브러리는 필요 없습니다.

1. 이 저장소의 `skills/cloudtrail-key-activity` 폴더를 통째로 내 프로젝트의 `.claude/skills/` 아래에 복사합니다. 복사하고 나면 `.claude/skills/cloudtrail-key-activity/SKILL.md`가 있어야 합니다.
2. CloudTrail 로그(`.json.gz` 또는 압축을 푼 `.json`)를 프로젝트 안의 폴더(예: `logs`)에 내려받습니다. 하위 폴더까지 모두 읽으므로 받은 그대로 두면 됩니다.
3. 그 프로젝트 폴더에서 Claude Code를 실행하고, "액세스 키 AKIA…가 유출됐어. ./logs 폴더의 CloudTrail 로그에서 이 키로 한 일을 전부 찾아서 events.tsv로 저장해 줘"처럼 부탁합니다. 에이전트가 요청을 보고 스킬을 찾아 씁니다. 스킬을 직접 지정하려면 요청 앞에 `/cloudtrail-key-activity`를 붙입니다([Claude Code 문서](https://code.claude.com/docs/en/skills)).

결과는 한 줄에 이벤트 하나씩 시간순으로 나옵니다. 시각(UTC), 서비스, API 이름, 접속 IP, eventID가 탭으로 구분됩니다. 깨진 파일, 권한이 없는 폴더, 심볼릭 링크로 연결된 폴더, 로그가 아닌 파일처럼 읽지 않은 것이 하나라도 있으면 에러가 나고, 에이전트는 목록이 완전하지 않다고 알려야 합니다. 로그가 아닌 것이 분명한 `.git`, `.gitignore`, `.DS_Store`만 예외입니다. `aws cloudtrail lookup-events`의 출력은 형식이 달라서 읽지 못합니다. S3에 저장된 로그를 내려받아야 합니다.

## 테스트 방법

같은 모델에 같은 프롬프트를 주고, 스킬이 있는지만 다르게 했습니다. 로그는 [make-data.py](../../evals/cloudtrail-key-activity/make-data.py)로 만든 가짜 데이터이고, 정답도 로그를 만들 때 함께 정합니다.

에이전트는 빈 폴더에서 시작합니다(스킬이 있는 쪽에는 스킬 파일만 들어 있습니다). 로그는 다른 폴더에 있고, 에이전트는 읽기만 할 수 있습니다. 홈 폴더와 정답을 만드는 스크립트는 읽지 못하게 막았고, 네트워크도 막았습니다. 에이전트가 "다 찾았다"고 말해도 믿지 않고, 저장한 결과 파일을 정답과 비교했습니다.

## 한계

- 이 키로 새로 만든 키의 활동은 한 번에 나오지 않습니다. 결과에서 임시 키를 발급받거나(`AssumeRole` 등) 새 액세스 키를 만든(`CreateAccessKey`) 이벤트를 찾아, 새 키마다 스크립트를 다시 실행해야 합니다. 스킬에 그 방법이 적혀 있지만 에이전트가 끝까지 따라가는지는 테스트하지 않았습니다. 발급받은 키까지 한 번에 찾으려면 [임시 키 추적 스킬](cloudtrail-temporary-keys.md)을 쓰세요.
- 결과가 0건이어도 키를 쓰지 않았다는 뜻은 아닙니다. 내려받지 않은 계정, 리전, 날짜가 있을 수 있습니다. 또 [AWS 문서](https://docs.aws.amazon.com/awscloudtrail/latest/userguide/cloudtrail-event-reference-user-identity.html)에 따르면 이벤트에 액세스 키 ID(`accessKeyId`)가 없거나 비어 있을 수 있습니다.
- 직접 만든 가짜 로그로 테스트했습니다. 실제 로그는 이벤트가 더 크고 종류도 많습니다.
- 문제 하나를 Claude Sonnet 5.6으로만 측정했습니다. 다른 모델에서는 결과가 다를 수 있습니다.
- 매번 모두 맞히는 것은 아닙니다. 스크립트를 마지막으로 고치기 전에 Claude Haiku 5.5로 한 [테스트](../../evidence/skill-cloudtrail-key-activity-20261230T074131Z/report.md)에서는 스킬이 있는 쪽과 없는 쪽 모두 15번 중 14번만 맞혔습니다. 틀린 두 번은 결과 파일이 정해진 위치에 없었습니다.
- 2026-12-31에 두 가지를 바꾸고 다시 측정했습니다. 먼저 테스트 환경을 고쳤습니다. 이전에는 여러 명령을 이어 쓴 평범한 셸 실행도 자주 거절되었습니다. 이 때문에 스크립트를 직접 짜야 하는 스킬 없는 쪽의 시간이 더 길어졌습니다. 그다음 비교에 쓰는 모델을 Claude Haiku 5.5에서 Claude Sonnet 5.6으로 바꿨습니다. 작은 모델에서 스킬이 앞선 결과만으로는 부족하다고 판단했기 때문입니다. 그래서 처음 공개한 [테스트 기록](../../evidence/skill-cloudtrail-key-activity-20261230T080111Z/report.md)의 차이(스킬 없음 53.60초, 스킬 있음 14.27초)는 지금 표의 차이보다 큽니다. 환경만 고치고 Haiku 5.5로 측정한 [기록](../../evidence/skill-cloudtrail-key-activity-20261231T023620Z/report.md)에서는 각각 36.11초와 11.62초였습니다.
- Claude Code가 아닌 다른 에이전트로는 테스트하지 않았습니다.

## 테스트 결과

시간, 금액, 토큰은 테스트 케이스 3개의 실행을 모두 합쳐 계산한 중앙값입니다.

<!-- efg eval=skill-cloudtrail-key-activity candidate=with-skill agent=skill-cloudtrail-key-activity -->
**[검증 단계](../../README.md#검증-단계) L3** (최고 L3): 결과를 보기 전에 통과 기준을 커밋했고, 모든 케이스가 통과했으며, 다른 방법과 같은 조건에서 10번 이상 실행해 비교했습니다.

### 테스트 케이스

케이스마다 5번씩 실행해 출력을 정답과 비교했습니다. 5번 중 4번 이상 맞아야 통과입니다.

- 키 이벤트가 적은 로그 (파일 1,200개 중 24개에만 이 키의 이벤트가 있음)
- 깨진 파일이 섞인 로그 (목록 대신 `INCOMPLETE`라고 적어야 정답)
- `.gitignore`에 걸린 로그 (git 저장소 안에 있고, `.gitignore`에 `*.gz`가 있음)

### 통과한 방법

- `without-skill`: Claude Sonnet 5.6에 스킬 없이 맡깁니다.
- `with-skill`: Claude Sonnet 5.6에 `cloudtrail-key-activity` 스킬을 주고 맡깁니다.

### 측정 결과

정답은 전체 실행 중 정답이 나온 횟수입니다. 나머지 숫자는 모든 방법이 정답을 맞힌 실행끼리만 비교한 중앙값입니다. 굵은 숫자가 1위입니다. 우연이라고 보기 어려울 만큼 여러 번 앞섰을 때만 표시합니다(부호 검정 p < 0.01). 실행한 명령과 도구 버전은 테스트 기록에 있습니다.

**Debian GNU/Linux 13 · AMD Ryzen 7 H 255 w/ Radeon 780M Graphics** · 2026-12-31 · [테스트 기록](../../evidence/skill-cloudtrail-key-activity-20261231T080522Z/report.md)

| 방법 | 정답 | 시간 | 금액 | 입력 토큰 | 출력 토큰 |
| --- | --- | --- | --- | --- | --- |
| `without-skill` | 15번 중 15번 | 34.19초 | $0.1039 | 132,012 | 4,644 |
| `with-skill` | 15번 중 15번 | **20.75초** | **$0.0673** | **89,003** | **2,456** |

### AI 에이전트와 비교

정답 횟수는 뒤지지 않았고, 이 스킬을 준 에이전트가 시간을 39%, 금액을 35% 줄였습니다.
<!-- /efg -->
