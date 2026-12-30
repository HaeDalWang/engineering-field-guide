# Terraform plan을 적용하면 없어지는 리소스를 전부 찾기

- 실험: terraform-plan-destroys-20261230T000133Z
- 시각: 2026-12-30T00:01:33Z ~ 2026-12-30T00:01:33Z
- 커밋: bbf571f132142e019702dbdabd4661ee4d5ebb64 (실행 전에 커밋한 정의)
- 환경: macOS 27.2.1 · Apple M5 · aarch64 · 10코어 · 메모리 32GB
- bash: GNU bash, version 5.3.9(1)-release (aarch64-apple-darwin25.1.0)
- 시작할 때 1분 평균 부하: 5.24
- 원본 출력에서 홈 폴더 경로와 pass_env 환경 변수의 값은 가렸다. 정답에 들어 있는 값은 가리지 않는다.

## 결과 요약

**macOS 27.2.1 · Apple M5** · 2026-12-30

맞게 답한 방법: `contains-delete`

틀린 방법:

- `text-grep`
  - 삭제와 교체, 모듈 제거가 섞인 plan → 5건 중 2건을 빠뜨리고도 정상 종료했다.
  - 저장하다 끊긴 plan → 실패로 끝나야 하는데 정상 종료했다.
- `only-delete`
  - 삭제와 교체, 모듈 제거가 섞인 plan → 5건 중 2건을 빠뜨리고도 정상 종료했다.

## 문제

plan을 승인하기 전에, 적용하면 사라지는 리소스의 주소를 빠짐없이 뽑는다.

- 성공: 주소 목록이 정답과 한 줄도 다르지 않다. 교체로 지워지는 것도 들어 있다.
- 실패: 지워지는 리소스가 빠진다. 또는 읽다 만 plan을 받고도 정상 종료한다.

## 재는 값

- 정답 여부: 하나라도 빠지면 그 리소스가 지워진다. plan 파일은 작아서 속도는 의미가 없어 재지 않는다.

## 정답 확인

| 방법 | mixed | nothing-deleted | no-resources | cut-file |
| --- | --- | --- | --- | --- |
| `text-grep` | 0/3 정답 | 3/3 정답 | 3/3 정답 | 0/3 정답 |
| `only-delete` | 0/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 |
| `contains-delete` | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 |

## 자료

- id: terraform-plans-v1
- sha256: 960eb9957260d6c429dcbe4176f5c5dfc419ffd1d9b8f4af97767cbce3ef4b5d
- 특징: plan 4개, 리소스 0~10개. 삭제, 양쪽 순서의 교체, for_each 항목 제거, 모듈 제거, forget(상태에서만 빼기)이 섞여 있다.
- 사용 권리: 직접 만든 자료. 클라우드 계정·사람 정보·경로 없음.
- 출처: source/main.tf를 make-plans.sh로 실제 Terraform 1.14.7에 돌려 얻은 plan. 정답은 main.tf에서 step을 바꿀 때 없어지도록 심은 5개이고, Terraform이 plan 끝에 적은 '5 to destroy'와 개수가 같다.

| 상황 | 파일 수 | 바이트 | 입력 해시 |
| --- | --- | --- | --- |
| mixed | 2 | 13495 | 6927af58f73babc8bbfcc5247e945ab28dde4fc649dcb37c65d4f399b94a68fc |
| nothing-deleted | 2 | 8459 | 163c9715e91352efab2adec832e78560db9cc63d8b78f0ca205f5bf4327ba8dd |
| no-resources | 2 | 825 | 116d2437b971dff125da30d041f4b86048525097575e57a52dcc53ec9c027510 |
| cut-file | 2 | 3600 | 69df698cb38bec01efdf385ebd670fbc02d20c3ab6e797f5b5e1b119e3476686 |

## 도구와 명령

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

## 알려진 한계

- 내장 리소스 terraform_data로 만든 작은 plan이다. 실제 클라우드 리소스로는 확인하지 않았다.
- 만들다 실패해 남은 옛 인스턴스(deposed)가 있는 plan은 시험하지 않았다.
- Terraform 1.14.7이 쓴 JSON이다. 다른 버전과 OpenTofu의 plan은 확인하지 않았다.

## 다시 해 보기

```bash
git checkout bbf571f132142e019702dbdabd4661ee4d5ebb64
efg run terraform-plan-destroys
```

## 검증 방법

이 폴더에서 다음을 실행한다.

```bash
shasum -a 256 -c SHA256SUMS
```
