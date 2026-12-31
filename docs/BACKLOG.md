# 백로그

끝낸 항목은 지우고 git 기록(`git log -p -- docs/BACKLOG.md`)에 남깁니다.

## 다음에 올릴 글

위에서부터 하나씩 확인합니다. 먼저 아무 정보도 없는 AI 에이전트에게 풀려 보고, 이미 잘 푸는 주제는 만들지 않습니다. 저장해 둔 JSON만으로 테스트할 수 있어 클러스터나 AWS 계정이 필요 없습니다.

1. `iam-user-permissions`: IAM 사용자의 권한을 그룹과 인라인 정책까지 빠짐없이 찾기 (`aws iam get-account-authorization-details`)
2. `cloudtrail-temporary-keys`: 유출된 키로 발급받은 임시 키의 활동까지 따라가기 (CloudTrail 로그)
3. `containers-without-limits`: CPU나 메모리 제한이 없는 컨테이너를 init 컨테이너까지 찾기 (`kubectl get pods -o json`)

## 할 일

### README에 글 목록 표와 사용한 토큰 넣기

- 등록: 2026-12-30
- README의 "가이드 목록"을 표로 바꾸고, 글마다 만드는 데 쓴 Claude Code 토큰을 적습니다. 토큰만으로 알기 어려우면 금액(달러)도 적습니다.
- 숫자는 손으로 쓰지 않습니다. Claude Code가 실행 결과(JSON)로 알려 주는 토큰과 금액을 저장해 두고, 표는 `efg`가 채웁니다.
- 처음 올린 글 3개는 만드는 데 쓴 토큰을 따로 재지 않았습니다. 추정해서 채우지 않고 "기록 없음"으로 둡니다.
