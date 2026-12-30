#!/bin/sh
# data/의 plan을 만든 방법. 테스트할 때는 실행하지 않는다. 다시 만들면 무작위 id와 시각만 달라진다.
# 사용법: sh make-plans.sh  (Terraform 1.14.7로 만들었다)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
cp -R "$here/source/." "$work"
cd "$work"
export TF_IN_AUTOMATION=1 CHECKPOINT_DISABLE=1

save() { # 케이스 이름, plan 파일
  mkdir -p "$here/data/$1/input"
  terraform show -json "$2" >"$here/data/$1/input/plan.json"
  terraform show -no-color "$2" >"$here/data/$1/input/plan.txt"
}

terraform init -input=false >/dev/null

# 새로 만들기만 하는 plan
terraform plan -input=false -out=create.tfplan >/dev/null
save nothing-deleted create.tfplan

# 삭제, 양쪽 순서의 교체, 모듈 제거가 섞인 plan. forget은 상태에서만 빼고 실물은 남긴다.
printf 'resource "terraform_data" "handed_over" { input = "other team" }\n' >handed_over.tf
terraform apply -input=false -auto-approve >/dev/null
printf 'removed {\n  from = terraform_data.handed_over\n  lifecycle { destroy = false }\n}\n' >handed_over.tf
terraform plan -input=false -var step=2 -out=mixed.tfplan >/dev/null
save mixed mixed.tfplan

# 리소스가 하나도 없는 plan
mkdir empty && cd empty
printf 'output "hello" { value = "world" }\n' >main.tf
terraform init -input=false >/dev/null
terraform plan -input=false -out=empty.tfplan >/dev/null
save no-resources empty.tfplan

# 저장하다 끊긴 JSON
mkdir -p "$here/data/cut-file/input"
head -c 3000 "$here/data/mixed/input/plan.json" >"$here/data/cut-file/input/plan.json"
head -c 600 "$here/data/mixed/input/plan.txt" >"$here/data/cut-file/input/plan.txt"

rm -rf "$work"
