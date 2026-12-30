# Engineering Field Guide

명령과 도구를 실제로 돌려 보고, 정답을 낸 것만 싣는 가이드다.
"빠르다", "이걸 써라" 같은 문장은 사람이 적지 않는다. `efg`가 실험 결과에서 계산해 글에 넣는다.

## 왜 필요한가

AWS 로그에서 유출된 액세스 키가 한 일을 찾는 명령이다.

```bash
rg -lz "$KEY" "$INPUT" | xargs gzip -dc | jq -r --arg key "$KEY" '.Records[] | select(.userIdentity.accessKeyId == $key)
  | [.eventTime, .eventSource, .eventName, .sourceIPAddress, .eventID] | @tsv' | sort -u
```

이 명령은 정답이 30건인 로그에서 0건을 찾고 오류 없이 끝났다([실험 기록](evidence/cloudtrail-key-activity-20261230T000133Z/report.md)).
로그 폴더가 `*.gz`를 무시하는 git 저장소 안에 있어서 `rg`가 파일을 건너뛴 것이다. 화면만 보면 "이 키는 아무 일도 하지 않았다"로 읽힌다.

그래서 여기서는 정답을 아는 자료로 먼저 채점하고, 맞힌 방법만 시간을 잰다. 틀린 방법과 그 출력도 근거에 남긴다.

## 글

- [유출된 액세스 키가 한 일을 CloudTrail 로그에서 전부 뽑기](guide/recipes/cloudtrail-key-activity.md)
- [Terraform plan을 적용하면 없어지는 리소스를 전부 찾기](guide/recipes/terraform-plan-destroys.md)
- [에이전트 스킬: 액세스 키가 한 일 찾기](guide/skills/cloudtrail-key-activity.md)

## 돌려 보기

```bash
cargo install --path .             # efg 설치
efg check                          # 남은 근거를 다시 채점하고, 글이 근거와 맞는지 본다
efg run terraform-plan-destroys    # 실험을 다시 한다
```

Linux에서 같은 실험을 하려면 Docker를 쓴다.

```bash
docker build -t efg .
docker run --rm -v "$PWD:/guide" efg run terraform-plan-destroys
```

## 글 하나를 더하는 순서

1. `evals/<이름>/eval.toml`에 문제, 자료와 정답, 후보 명령, 재는 값과 그 이유를 적는다. [작은 예](evals/terraform-plan-destroys/eval.toml)
2. 커밋한다. 결과를 보기 전에 기준을 정했다는 증거가 된다.
3. `efg run <이름>`으로 돌린다. 틀린 후보도 근거에 그대로 남는다.
4. `guide/`에 글을 쓰고, 근거가 들어갈 자리에 `<!-- efg eval=<이름> -->`와 `<!-- /efg -->` 두 줄을 넣는다.
5. `efg check --fix`를 돌리면 등급과 비교 문장이 채워진다.

후보는 명령 한 덩어리다. CLI 도구, 스크립트, 에이전트 실행이 모두 후보가 될 수 있다.

## 등급

- **L0 조사만 함**: 문서만 읽었다.
- **L1 실행 확인**: 돌려 보니 정답이 나왔다. 문제 정의가 없거나 세 번을 채우지 못했다.
- **L2 문제 해결 확인**: 문제와 실패 조건을 정했고, 모든 상황에서 세 번 이상 정답이었다.
- **L3 비교 평가됨**: 기준을 먼저 커밋했고, 같은 자료로 다른 방법과 10번 이상 겨뤘고, 한계를 적었다.

`guide/recipes/`에는 L2부터 실을 수 있다.

## 어디까지 믿을 수 있나

- 커밋된 근거를 고치거나 지우면 `efg check`가 잡는다. 커밋하기 전에 지운 실험과, 처음부터 원본 출력까지 통째로 꾸민 근거는 못 잡는다. 확인하려면 다시 돌려야 한다.
- 비교 표현 검사는 정해 둔 단어만 찾는다. 돌려 말한 문장은 지나칠 수 있다.
- 시간과 메모리는 한 실험 안에서만 비교한다. 다른 컴퓨터의 숫자와 견주지 않는다.
- 메모리는 가장 큰 프로세스 하나의 값이다. 여러 프로세스를 쓰는 방법은 합계가 더 크다.
- 후보 명령을 가둬 두지는 않는다. 에이전트처럼 스스로 돌아다니는 후보는 정답을 만드는 스크립트를 찾아낼 수 있다. [agent.sh](evals/skill-cloudtrail-key-activity/agent.sh)처럼 읽을 수 있는 곳을 막고 돌린다.

이렇게 만든 이유는 [docs/HOW-IT-WORKS.html](docs/HOW-IT-WORKS.html)에 있다. 내려받아 브라우저로 연다.

## 라이선스

[MIT](LICENSE)
