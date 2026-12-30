# Terraform plan에서 삭제될 리소스 전부 찾기

이 저장소의 테스트 도구 `efg`가 자동으로 만든 보고서입니다. 테스트에 쓴 파일은 이 폴더의 `definition/`에, 정답은 `expected/`에, 방법마다 나온 출력은 `raw/`에 있습니다.

- 테스트 이름: terraform-plan-destroys
- 실행한 시각: 2026-12-30T01:19:32Z ~ 2026-12-30T01:19:33Z
- 커밋: e1d405fb3744e74be844675f9e0749ca79ead678 (테스트 정의를 커밋한 뒤에 실행)
- 환경: macOS 27.2.1 · Apple M5 · aarch64 · 10코어 · 메모리 32GB
- bash: GNU bash, version 5.3.9(1)-release (aarch64-apple-darwin25.1.0)
- 시작할 때 시스템 부하(1분 load average): 3.17
- 저장된 출력에서 홈 폴더 경로는 `~`로 가렸습니다. 정답에 들어 있는 값은 가리지 않습니다.

## 결과 요약

### 테스트 케이스

케이스마다 3번씩 실행해 출력을 정답과 비교했습니다. 한 번이라도 틀리면 실패입니다.

- 삭제와 교체가 섞인 plan
- 새로 만들기만 하는 plan (0건이 정답)
- 리소스가 없는 plan (0건이 정답)
- 저장하다 끊긴 plan: 에러가 나야 정상

### 통과한 방법

- `contains-delete`: `actions`에 `delete`가 들어 있는 리소스를 모두 고릅니다. 교체되는 리소스도 포함됩니다.

### 테스트 환경

**macOS 27.2.1 · Apple M5** · 2026-12-30

### 실패한 방법

- `text-grep`: 터미널에 나오는 plan 출력에서 `will be destroyed`를 검색합니다.
  - 삭제와 교체가 섞인 plan: 정답 5건 중 2건이 빠졌습니다 (exit code 0)
  - 저장하다 끊긴 plan: 에러가 나야 하는데 나지 않았습니다 (exit code 0)
- `only-delete`: `actions`가 정확히 `["delete"]`인 리소스만 고릅니다.
  - 삭제와 교체가 섞인 plan: 정답 5건 중 2건이 빠졌습니다 (exit code 0)

## 문제

plan을 승인하기 전에, 적용하면 삭제되는 리소스의 주소를 모두 찾습니다.

- 통과: 출력이 정답과 완전히 같습니다. 교체되는 리소스도 들어 있습니다.
- 실패: 삭제되는 리소스가 빠집니다. 또는 저장하다 끊긴 plan을 받고도 에러 없이 끝납니다.

## 무엇을 왜 측정했나

- 정답 여부: 하나라도 놓치면 그 리소스가 그대로 삭제됩니다. plan 파일은 작아서 시간은 측정하지 않았습니다.

## 케이스별 정답 횟수

| 케이스 | `text-grep` | `only-delete` | `contains-delete` |
| --- | --- | --- | --- |
| 삭제와 교체가 섞인 plan | 3번 중 0번 | 3번 중 0번 | 3번 중 3번 |
| 새로 만들기만 하는 plan | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |
| 리소스가 없는 plan | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |
| 저장하다 끊긴 plan | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 |

## 테스트 데이터

- 이름: terraform-plans-v1
- 구성: plan 4개(리소스 0~10개). 삭제, 교체(삭제 후 생성, 생성 후 삭제), for_each 항목 제거, 모듈 제거, state에서만 빼기(removed 블록)가 섞여 있습니다.
- 만든 방법: source/main.tf를 Terraform 1.14.7로 실행해 만든 실제 plan입니다(make-plans.sh). 정답은 main.tf에서 삭제되거나 교체되도록 미리 정해 둔 리소스 5개입니다. Terraform이 plan 끝에 표시한 '5 to destroy'와 개수가 같습니다.
- 사용 권리: 직접 만든 데이터입니다. 클라우드 계정 정보, 개인정보, 파일 경로는 들어 있지 않습니다.
- sha256: 960eb9957260d6c429dcbe4176f5c5dfc419ffd1d9b8f4af97767cbce3ef4b5d

| 케이스 | 파일 수 | 크기(바이트) | 입력 sha256 |
| --- | --- | --- | --- |
| 삭제와 교체가 섞인 plan | 2 | 13,495 | 6927af58f73babc8bbfcc5247e945ab28dde4fc649dcb37c65d4f399b94a68fc |
| 새로 만들기만 하는 plan | 2 | 8,459 | 163c9715e91352efab2adec832e78560db9cc63d8b78f0ca205f5bf4327ba8dd |
| 리소스가 없는 plan | 2 | 825 | 116d2437b971dff125da30d041f4b86048525097575e57a52dcc53ec9c027510 |
| 저장하다 끊긴 plan | 2 | 3,600 | 69df698cb38bec01efdf385ebd670fbc02d20c3ab6e797f5b5e1b119e3476686 |

## 실행한 명령과 도구 버전

### `text-grep`

- grep: grep (BSD grep, GNU compatible) 2.6.0-FreeBSD

```bash
grep 'will be destroyed' "$INPUT/plan.txt" | awk '{print $2}' | sort
```

### `only-delete`

- jq: jq-1.8.2

```bash
set -o pipefail
jq -r '(.resource_changes // [])[] | select(.change.actions == ["delete"]) | .address' "$INPUT/plan.json" | sort
```

### `contains-delete`

- jq: jq-1.8.2

```bash
set -o pipefail
jq -r '(.resource_changes // [])[] | select(.change.actions | index("delete")) | .address' "$INPUT/plan.json" | sort
```

## 한계

- Terraform 내장 리소스 terraform_data로 만든 작은 plan으로 테스트했습니다. AWS 같은 실제 클라우드 리소스로는 테스트하지 않았습니다.
- 교체하다 실패해서 남은 기존 리소스(deposed)가 있는 plan은 테스트하지 않았습니다.
- Terraform 1.14.7로 만든 plan입니다. 다른 버전과 OpenTofu는 테스트하지 않았습니다.

## 다시 실행하기

```bash
git checkout e1d405fb3744e74be844675f9e0749ca79ead678
efg run terraform-plan-destroys
```

## 기록이 바뀌지 않았는지 확인하기

이 폴더에서 실행합니다.

```bash
shasum -a 256 -c SHA256SUMS
```
