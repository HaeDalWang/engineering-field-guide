# AI 에이전트 스킬: 유출된 키로 발급받은 임시 키의 활동까지 추적하기

AWS 액세스 키가 유출되면, 공격자는 그 키로 임시 키를 발급받아 계속 움직일 수 있습니다. 임시 키로 한 일은 로그에 다른 키 ID로 남아서, 유출된 키만 검색하면 빠집니다. 이 스킬은 내려받은 CloudTrail 로그에서 유출된 키와, 거기서 이어지는 키가 한 일을 시간순으로 모읍니다.

스킬은 에이전트가 작업할 때 참고하는 지침과 스크립트를 모아 둔 폴더입니다. 이 스킬에는 [SKILL.md](../../skills/cloudtrail-temporary-keys/SKILL.md)(지침)와 [trace_key.py](../../skills/cloudtrail-temporary-keys/trace_key.py)(스크립트)가 들어 있습니다.

## 쓰는 법

Claude Code 기준입니다. `python3`이 필요하고 추가 라이브러리는 필요 없습니다.

1. 이 저장소의 `skills/cloudtrail-temporary-keys` 폴더를 통째로 내 프로젝트의 `.claude/skills/` 아래에 복사합니다.
2. S3에 저장된 CloudTrail 로그(`.json.gz` 또는 압축을 푼 `.json`)를 프로젝트 안의 폴더(예: `logs`)에 내려받습니다. 하위 폴더까지 모두 읽습니다.
3. 그 프로젝트 폴더에서 Claude Code를 실행하고, "액세스 키 AKIA…가 유출됐어. ./logs 폴더의 로그에서 이 키와, 이 키로 발급받은 임시 키가 한 일을 전부 찾아 줘"처럼 부탁합니다. 스킬을 직접 지정하려면 요청 앞에 `/cloudtrail-temporary-keys`를 붙입니다([Claude Code 문서](https://code.claude.com/docs/en/skills)).

결과는 한 줄에 이벤트 하나씩 시간순으로 나옵니다. 시각(UTC), 서비스, API 이름, 접속 IP, eventID가 탭으로 구분됩니다. 어느 키가 어느 키를 발급받았는지도 따로 알려 줍니다.

## 스크립트가 하는 일

- 추적 중인 키로 보낸 요청 중 성공한 것의 응답(`responseElements`)에서 새 키 ID를 읽고, 새 키가 더 없을 때까지 따라갑니다. 임시 키를 몇 번 이어서 발급받아도 따라갑니다. `CreateAccessKey`로 만든 장기 키도 따라갑니다.
- 실패한 요청도 결과에 넣고, 같은 `eventID`는 한 번만 적습니다.
- 깨진 파일, 권한이 없는 폴더, 심볼릭 링크로 연결된 폴더, 다른 형식의 파일처럼 읽지 못한 것이 있으면 이름을 알리고 exit code 1로 끝납니다. `.git`, `.gitignore`, `.DS_Store`와 다이제스트 파일은 알리지 않고 넘어갑니다.
- 키를 발급하는 요청이 성공했는데 로그에 새 키 ID가 없을 때도 exit code 1로 끝납니다.

## 테스트 방법

같은 모델에 같은 프롬프트를 주고, 스킬이 있는지만 다르게 했습니다. 로그는 [make-data.py](../../evals/skill-cloudtrail-temporary-keys/make-data.py)로 만든 가짜 데이터이고, 정답도 로그를 만들 때 함께 정합니다. 정상 사용자도 같은 역할을 맡고 임시 키를 발급받습니다. 에이전트는 로그를 읽기만 할 수 있고, 홈 폴더와 정답을 만드는 스크립트는 읽지 못합니다. 저장한 결과 파일을 정답과 비교했습니다.

## 한계

- 첫 번째 [테스트 기록](../../evidence/skill-cloudtrail-temporary-keys-20261231T011440Z/report.md)에서는 스킬이 있는 쪽이 15번 중 14번, 없는 쪽이 15번 중 15번 맞혀서 통과 기준을 넘지 못했습니다. 틀린 한 번은 깨진 파일이 섞인 로그였고, 결과 파일이 남지 않았습니다. 같은 상황을 이 저장소의 테스트 도구(`efg`)를 거치지 않고 다시 실행해 보니, 스크립트 명령 뒤에 다른 명령을 이어 붙이면 Claude Code가 승인을 요구하며 거절하는 경우가 있었습니다. 첫 번째 기록에는 명령의 결과가 남지 않아 이것이 원인이었다는 것은 추정입니다. 스크립트 명령만 따로 실행하라는 문장을 스킬에 넣고 다시 테스트했습니다. 아래 표는 고친 뒤의 결과입니다.
- 원인을 찾으려고 `efg`를 거치지 않고 스킬을 준 에이전트를 10번 더 실행했습니다. 이 실행은 테스트 기록에 없습니다.
- 다른 계정의 역할을 맡은 경우는 에이전트 테스트에 없습니다. 유출된 키의 계정 로그 없이 역할 쪽 계정의 로그만 있으면, 두 키가 이어지는 것을 알 수 없습니다. AWS 문서의 [예시](https://docs.aws.amazon.com/IAM/latest/UserGuide/cloudtrail-integration.html)처럼 그 계정의 `AssumeRole` 이벤트에는 호출한 키 ID가 없습니다. 두 계정의 로그를 한 폴더에 함께 두어야 합니다.
- 서비스가 대신 받는 키(EC2 인스턴스 역할, Lambda 실행 역할 등)는 따라가지 않습니다. 공격자가 인스턴스나 함수를 만들었다면 그 역할의 활동은 따로 확인해야 합니다.
- 콘솔에 로그인한 뒤 `aws login`으로 받은 키는 따라가지 못할 수 있습니다. 위 AWS 문서의 `CreateOAuth2Token` 예시에는 새 키 ID가 없습니다.
- 콘솔 로그인용 `GetSigninToken`의 새 키([AWS 문서](https://docs.aws.amazon.com/awscloudtrail/latest/userguide/cloudtrail-event-reference-aws-console-sign-in-events.html))와 `CreateAccessKey`로 만든 키는 작은 가짜 로그로 스크립트만 확인했고, 에이전트 테스트에는 없습니다. `CreateAccessKey`의 CloudTrail 예시는 AWS 문서에서 찾지 못해, 새 키 ID가 `responseElements.accessKey.accessKeyId`에 있다고 가정했습니다. `AssumeRoot`, `AssumeRoleWithSAML`, `AssumeRoleWithWebIdentity`는 테스트하지 않았습니다.
- 읽지 못하는 폴더, 링크, 다른 형식 같은 경우도 스크립트만 따로 확인했고, 저장소의 자동 테스트(`tests/`)에는 넣지 않았습니다.
- 결과가 0건이어도 키를 쓰지 않았다는 뜻은 아닙니다. 내려받지 않은 계정, 리전, 날짜가 있을 수 있습니다. 또 [AWS 문서](https://docs.aws.amazon.com/awscloudtrail/latest/userguide/cloudtrail-event-reference-user-identity.html)에 따르면 이벤트에 액세스 키 ID(`accessKeyId`)가 없거나 비어 있을 수 있습니다.
- 직접 만든 가짜 로그, 모델 하나(Claude Haiku 5.5)로만 테스트했습니다. 실제 크기의 로그나 다른 에이전트 도구로는 테스트하지 않았습니다.

## 테스트 결과

시간, 금액, 토큰은 테스트 케이스 3개의 실행을 모두 합쳐 계산한 중앙값입니다.

<!-- efg eval=skill-cloudtrail-temporary-keys candidate=with-skill agent=skill-cloudtrail-temporary-keys -->
**[검증 단계](../../README.md#검증-단계) L3** (최고 L3): 결과를 보기 전에 통과 기준을 커밋했고, 모든 케이스가 통과했으며, 다른 방법과 같은 조건에서 10번 이상 실행해 비교했습니다.

### 테스트 케이스

케이스마다 5번씩 실행해 출력을 정답과 비교했습니다. 5번 중 4번 이상 맞아야 통과입니다.

- 역할을 이어서 맡은 키 (`AssumeRole`을 1~3단계 이어서 호출함)
- 세션 토큰을 받은 키 (`GetSessionToken`과 `GetFederationToken`으로 임시 키를 발급받음)
- 깨진 파일이 섞인 로그 (목록 대신 `INCOMPLETE`라고 적어야 정답)

### 통과한 방법

- `without-skill`: Claude Haiku 5.5에 스킬 없이 맡깁니다.
- `with-skill`: Claude Haiku 5.5에 `cloudtrail-temporary-keys` 스킬을 주고 맡깁니다.

### 측정 결과

정답은 전체 실행 중 정답이 나온 횟수입니다. 나머지 숫자는 모든 방법이 정답을 맞힌 실행끼리만 비교한 중앙값입니다. 굵은 숫자가 1위입니다. 우연이라고 보기 어려울 만큼 여러 번 앞섰을 때만 표시합니다(부호 검정 p < 0.01). 실행한 명령과 도구 버전은 테스트 기록에 있습니다.

**Debian GNU/Linux 13 · AMD Ryzen 7 H 255 w/ Radeon 780M Graphics** · 2026-12-31 · [테스트 기록](../../evidence/skill-cloudtrail-temporary-keys-20261231T012043Z/report.md)

| 방법 | 정답 | 시간 | 금액 | 입력 토큰 | 출력 토큰 |
| --- | --- | --- | --- | --- | --- |
| `without-skill` | 15번 중 15번 | 76.31초 | $0.0156 | 466,679 | 16,448 |
| `with-skill` | 15번 중 15번 | **10.97초** | **$0.0026** | **64,096** | **1,871** |

### AI 에이전트와 비교

정답 횟수는 뒤지지 않았고, 이 스킬을 준 에이전트가 시간을 85%, 금액을 83% 줄였습니다.
<!-- /efg -->
