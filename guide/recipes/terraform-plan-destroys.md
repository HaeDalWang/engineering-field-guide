# Terraform plan을 적용하면 없어지는 리소스를 전부 찾기

## 문제

plan이 길면 지워지는 리소스를 눈으로 세다가 놓친다.
교체(replace)도 지웠다가 다시 만드는 일이다. 데이터베이스라면 데이터가 사라지므로 함께 찾아야 한다.

## 전제 조건

- `jq`가 있어야 한다.
- 검토할 plan을 파일로 저장해 둔다.

## 입력

`INPUT` 폴더의 `plan.json`. `terraform show -json`에 plan 파일을 넘겨 얻은 출력이다.

## 기대 출력

지워지는 리소스의 주소가 한 줄에 하나씩 나온다.

```text
module.old[0].terraform_data.inside
terraform_data.removed[0]
terraform_data.replaced
terraform_data.replaced_new_first
terraform_data.worker["b"]
```

## 실행 순서

```bash
set -o pipefail
jq -r '(.resource_changes // [])[] | select(.change.actions | index("delete")) | .address' "$INPUT/plan.json" | sort
```

## 검증 방법

줄 수를 plan 끝의 `Plan: … to destroy` 숫자와 비교한다. 다르면 plan 파일부터 다시 만든다.

## 실패 조건

- `actions`가 정확히 `["delete"]`인 것만 고르면 교체가 빠진다. 교체는 `["delete","create"]`나 `["create","delete"]`로 적힌다.
- 사람이 읽는 출력에서 `will be destroyed`를 찾아도 교체가 빠진다. 교체는 `must be replaced`로 적힌다.
- 리소스가 하나도 없는 plan에는 `resource_changes`가 없다. `// []`가 없으면 오류가 난다.

## 근거

<!-- efg eval=terraform-plan-destroys -->
**검증 등급 L2: 문제 해결 확인**

**Debian GNU/Linux 13 · aarch64 · 컨테이너** · 2026-12-30 · [실험 기록](../../evidence/terraform-plan-destroys-20261230T000936Z/report.md)

**macOS 27.2.1 · Apple M5** · 2026-12-30 · [실험 기록](../../evidence/terraform-plan-destroys-20261230T000133Z/report.md)

맞게 답한 방법: `contains-delete`

틀린 방법:

- `text-grep`
  - 삭제와 교체, 모듈 제거가 섞인 plan → 5건 중 2건을 빠뜨리고도 정상 종료했다.
  - 저장하다 끊긴 plan → 실패로 끝나야 하는데 정상 종료했다.
- `only-delete`
  - 삭제와 교체, 모듈 제거가 섞인 plan → 5건 중 2건을 빠뜨리고도 정상 종료했다.
<!-- /efg -->

## 알려진 한계

- 내장 리소스로 만든 작은 plan으로 확인했다. 실제 클라우드 리소스와 다른 Terraform 버전은 확인하지 않았다.
- 만들다 실패해 남은 옛 인스턴스(deposed)가 있는 plan은 시험하지 않았다.
- `removed` 블록으로 상태에서만 빼는 리소스(forget)는 실물이 남으므로 목록에 넣지 않는다.
