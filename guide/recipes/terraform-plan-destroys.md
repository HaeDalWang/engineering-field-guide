# Terraform plan에서 삭제될 리소스 전부 찾기

## 문제

plan이 길면 삭제되는 리소스를 눈으로 찾다가 놓칩니다. 교체(replace)도 기존 리소스를 삭제하고 새로 만드는 작업입니다. 데이터베이스가 교체되면 데이터가 사라질 수 있으므로 삭제와 교체를 함께 찾아야 합니다.

## 준비

- `jq`가 필요합니다.
- `terraform plan -out=tfplan`으로 plan을 저장하고, `terraform show -json tfplan > plan.json`으로 JSON 파일을 만듭니다.

## 입력

아래 명령은 `INPUT`에 지정한 폴더에서 `plan.json`을 읽습니다. `plan.json`이 현재 폴더에 있으면 `export INPUT=.`을 먼저 실행합니다.

## 실행 방법

`actions` 목록에 `delete`가 들어 있는 리소스의 주소를 출력합니다. [Terraform 문서](https://developer.hashicorp.com/terraform/internals/json-format#change-representation)도 이 목록에 `delete`가 들어 있는지만 보면 삭제와 두 가지 교체를 모두 찾을 수 있게 형식을 만들었다고 설명합니다. 첫 줄은 `plan.json`이 깨져 있을 때 에러를 놓치지 않게 하는 셸 설정입니다.

```bash
set -o pipefail
jq -r '(.resource_changes // [])[] | select(.change.actions | index("delete")) | .address' "$INPUT/plan.json" | sort
```

## 결과 예시

삭제되거나 교체되는 리소스의 주소가 한 줄에 하나씩 나옵니다. 아래는 테스트용 리소스 `terraform_data`의 결과이고, 실제로는 `aws_db_instance.main` 같은 주소가 나옵니다.

```text
module.old[0].terraform_data.inside
terraform_data.removed[0]
terraform_data.replaced
terraform_data.replaced_new_first
terraform_data.worker["b"]
```

## 결과 확인

출력된 줄 수가 `terraform show tfplan` 끝에 나오는 `Plan: … to destroy`의 숫자와 같아야 합니다. 교체되는 리소스도 이 숫자에 들어 있습니다. 숫자가 다르면 먼저 `plan.json`을 다시 만들어 봅니다. 그래도 다르면 이 명령의 결과를 믿지 말고 `terraform show tfplan`의 출력을 직접 읽습니다.

## 이렇게 하면 틀립니다

- **`actions`가 정확히 `["delete"]`인 것만 고르기**: 교체를 놓칩니다. 교체는 `["delete","create"]` 또는 `["create","delete"]`로 나옵니다.
- **plan 출력에서 `will be destroyed`를 검색하기**: 교체를 놓칩니다. 교체는 `must be replaced`로 나옵니다.
- **`// []`를 빼기**: 리소스가 없는 plan에는 `resource_changes`가 없어서 `jq`가 에러를 냅니다.

## 한계

- 직접 만든 작은 plan 4개로 테스트했습니다. AWS 같은 실제 클라우드 리소스와 Terraform 1.14.7이 아닌 버전은 테스트하지 않았습니다.
- 교체하다 실패해서 남은 기존 리소스(deposed)가 있는 plan은 테스트하지 않았습니다.
- `removed` 블록으로 state에서만 빼는 리소스는 실제로 삭제되지 않으므로 결과에 나오지 않습니다.

## 테스트 결과

위에서 소개한 명령은 `contains-delete`로 나옵니다. 나머지는 비교하려고 함께 테스트한 방법입니다. 파일이 작아서 시간은 측정하지 않았습니다.

<!-- efg eval=terraform-plan-destroys -->
**[검증 단계](../../README.md#검증-단계) L2** (최고 L3): 통과 기준을 정해 놓고 케이스마다 3번 이상 실행했고, 모든 케이스가 통과했습니다.

### 테스트 케이스

케이스마다 3번씩 실행해 출력을 정답과 비교했습니다. 한 번이라도 틀리면 실패입니다.

- 삭제와 교체가 섞인 plan
- 새로 만들기만 하는 plan (0건이 정답)
- 리소스가 없는 plan (0건이 정답)
- 저장하다 끊긴 plan: 에러가 나야 정상

### 통과한 방법

- `contains-delete`: `actions`에 `delete`가 들어 있는 리소스를 모두 고릅니다. 교체되는 리소스도 포함됩니다.

### 테스트 환경

실행한 명령과 도구 버전은 테스트 기록에 있습니다.

**Debian GNU/Linux 13 · aarch64 · 컨테이너** · 2026-12-30 · [테스트 기록](../../evidence/terraform-plan-destroys-20261230T015503Z/report.md)

**macOS 27.2.1 · Apple M5** · 2026-12-30 · [테스트 기록](../../evidence/terraform-plan-destroys-20261230T014644Z/report.md)

### 실패한 방법

- `text-grep`: 터미널에 나오는 plan 출력에서 `will be destroyed`를 검색합니다.
  - 삭제와 교체가 섞인 plan: 정답 5건 중 2건이 빠졌습니다 (exit code 0)
  - 저장하다 끊긴 plan: 에러가 나야 하는데 나지 않았습니다 (exit code 0)
- `only-delete`: `actions`가 정확히 `["delete"]`인 리소스만 고릅니다.
  - 삭제와 교체가 섞인 plan: 정답 5건 중 2건이 빠졌습니다 (exit code 0)
<!-- /efg -->
