# 내장 리소스(terraform_data)만 써서 네트워크와 클라우드 계정 없이 진짜 plan을 만든다.
variable "step" {
  type    = number
  default = 1
}

locals { first = var.step == 1 }

resource "terraform_data" "kept" { input = "same" }

resource "terraform_data" "changed" { input = "v${var.step}" }

resource "terraform_data" "replaced" { triggers_replace = var.step }

resource "terraform_data" "replaced_new_first" {
  triggers_replace = var.step
  lifecycle { create_before_destroy = true }
}

resource "terraform_data" "worker" {
  for_each = local.first ? toset(["a", "b"]) : toset(["a", "c"])
  input    = each.key
}

resource "terraform_data" "removed" { count = local.first ? 1 : 0 }

module "old" {
  source = "./old"
  count  = local.first ? 1 : 0
}
