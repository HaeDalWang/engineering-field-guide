# Engineering Field Guide

정답을 미리 만들어 둔 테스트 데이터로 직접 돌려 보고, 정답이 나온 명령어만 올리는 가이드입니다.

CLI 명령어뿐 아니라 AI 에이전트용 스킬(에이전트가 참고할 지침과 스크립트를 모아 둔 폴더)도 같은 방식으로 테스트합니다. 이 저장소에 들어 있는 Rust CLI `efg`가 테스트를 실행하고, 글에 들어가는 테스트 결과까지 자동으로 씁니다.

## 만든 이유

유출된 AWS 액세스 키로 무슨 일을 했는지 CloudTrail 로그에서 찾으려고 이 명령을 테스트했습니다.

```bash
rg -lz "$KEY" "$INPUT" | xargs gzip -dc | jq -r --arg key "$KEY" '.Records[] | select(.userIdentity.accessKeyId == $key)
  | [.eventTime, .eventSource, .eventName, .sourceIPAddress, .eventID] | @tsv' | sort -u
```

정답은 30건인데 0건이 나왔습니다. 에러도 없었고 exit code는 0이었습니다.

로그 폴더가 git 저장소 안에 있고 `.gitignore`에 `*.gz`가 있어서, ripgrep(`rg`)이 로그 파일을 전부 건너뛴 것입니다. 이 결과만 보면 유출된 키로 아무 일도 없었다고 오해하게 됩니다.

그래서 이 가이드에는 정답과 비교해 본 명령만 올립니다. 위 테스트의 전체 기록은 [report.md](evidence/cloudtrail-key-activity-20261230T015121Z/report.md)에 있습니다.

## 가이드 목록

- [유출된 액세스 키로 한 일을 CloudTrail 로그에서 전부 찾기](guide/recipes/cloudtrail-key-activity.md)
- [Terraform plan에서 삭제될 리소스 전부 찾기](guide/recipes/terraform-plan-destroys.md)
- [상태는 Running인데 준비가 안 된 Pod 전부 찾기](guide/recipes/pods-not-ready.md)
- [AI 에이전트 스킬: CloudTrail 로그에서 액세스 키 추적하기](guide/skills/cloudtrail-key-activity.md)

## 어떻게 테스트하나

1. 테스트 데이터와 정답을 스크립트로 함께 만듭니다.
2. 같은 문제를 푸는 여러 방법을 같은 데이터로 실행하고 출력을 정답과 비교합니다. 깨진 파일이나 빈 폴더 같은 테스트 케이스도 넣습니다.
3. 한 번이라도 틀린 방법은 실패로 처리합니다. 실행할 때마다 답이 달라지는 AI 에이전트는 통과 기준을 따로 정합니다(예: 5번 중 4번 이상).
4. 속도가 중요한 문제라면, 통과한 방법만 번갈아 가며 20번씩 실행해 시간과 메모리를 측정합니다.
5. 실패한 방법의 출력까지 모든 기록을 `evidence/` 폴더에 남깁니다.

글에 들어가는 테스트 결과는 `efg`가 기록을 보고 채웁니다. 사람이 숫자를 고치거나 본문에 "빠르다", "추천한다"라고 적으면 검사 명령(`efg check`)에서 에러가 납니다.

## 검증 단계

글마다 얼마나 확인했는지를 `L0`부터 `L3`까지로 표시합니다. 글쓴이가 정하지 않고 `efg`가 테스트 정의와 기록을 보고 매깁니다.

- `L0`: 직접 실행해 보지 않고 문서만 보고 정리했습니다.
- `L1`: 직접 실행해 보니 정답이 나왔습니다.
- `L2`: 통과 기준을 정해 놓고 테스트 케이스마다 3번 이상 실행했고, 모든 케이스가 통과했습니다.
- `L3`: `L2`에 더해, 결과를 보기 전에 통과 기준을 커밋했고, 다른 방법과 같은 조건에서 10번 이상 실행해 비교했습니다. 테스트의 한계도 적어 두었습니다.

명령어를 소개하는 글은 `L2` 이상만 올립니다. 지금 있는 글은 모두 `L2`나 `L3`입니다.

## 직접 돌려 보기

가이드의 명령어만 쓰려면 이 저장소를 설치하지 않아도 됩니다. 명령어에 필요한 도구는 글마다 "준비"에 적혀 있습니다.

테스트를 직접 실행하려면 Rust와 `jq`가 필요합니다. 아래 명령은 `efg`를 설치하고 가장 짧은 테스트(약 1초)를 실행합니다.

```bash
git clone https://github.com/HaeDalWang/engineering-field-guide
cd engineering-field-guide
cargo install --path .
efg check
efg run terraform-plan-destroys
```

- `efg check`: `evidence/`에 저장된 출력을 정답과 다시 비교하고, 글에 적힌 결과가 테스트 기록과 같은지 검사합니다.
- `efg run <테스트 이름>`: 테스트를 실행하고 결과를 `evidence/`에 새 폴더로 저장합니다. 테스트 이름은 `evals/` 아래의 폴더 이름입니다. 새 기록이 생기면 글에 적힌 결과와 달라지므로, `efg check --fix`로 글의 결과를 다시 채웁니다.

CloudTrail 테스트에는 `python3`이 필요하고 `rg`와 `duckdb`도 쓰입니다. `rg`나 `duckdb`가 없으면 그 도구를 쓰는 방법만 건너뜁니다. AI 에이전트 테스트는 로그인된 Claude Code가 필요하고, 에이전트를 30번 실행하므로 그만큼 사용량을 씁니다.

Rust를 설치하지 않으려면, 저장소를 내려받은 폴더에서 Docker로 실행할 수도 있습니다.

```bash
docker build -t efg .
docker run --rm -v "$PWD:/guide" efg run terraform-plan-destroys
```

이미지에는 CloudTrail 테스트에 필요한 도구도 들어 있습니다. AI 에이전트 테스트는 Docker로 실행할 수 없습니다.

## 알아 둘 점

- 이미 커밋한 테스트 기록을 누가 고치거나 지우면 `efg check`가 git 기록을 보고 찾아냅니다. 커밋하기 전에 지운 기록이나, 처음부터 가짜로 만든 기록은 찾지 못합니다. 의심되면 `efg run`으로 다시 돌려 보면 됩니다.
- `evidence/`에는 예전 테스트 정의로 실행한 기록도 남아 있습니다. 글에 나오는 결과는 지금 테스트 정의로 실행한 기록만 씁니다.
- 시간과 메모리는 같은 컴퓨터에서 함께 실행한 것끼리만 비교합니다.
- `efg`는 샌드박스 없이 내 셸에서 명령을 그대로 실행합니다. 남이 만든 테스트는 내용을 읽어 본 뒤에 돌리세요.

## 더 보기

- 새 글을 추가하는 방법: [CONTRIBUTING.md](CONTRIBUTING.md)
- 이렇게 설계한 이유: [docs/HOW-IT-WORKS.html](docs/HOW-IT-WORKS.html) (내려받아 브라우저로 여세요)

## 라이선스

[MIT](LICENSE)
