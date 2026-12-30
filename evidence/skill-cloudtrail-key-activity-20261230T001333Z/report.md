# cloudtrail-key-activity 스킬이 있으면 에이전트가 더 잘하는가

- 실험: skill-cloudtrail-key-activity-20261230T001333Z
- 시각: 2026-12-30T00:13:33Z ~ 2026-12-30T00:16:09Z
- 커밋: 92170200565b93cd254feb929101c7ab7f360638 (실행 전에 커밋한 정의)
- 환경: macOS 27.2.1 · Apple M5 · aarch64 · 10코어 · 메모리 32GB
- bash: GNU bash, version 5.3.9(1)-release (aarch64-apple-darwin25.1.0)
- 시작할 때 1분 평균 부하: 4.9
- 환경 변수: `KEY=AKIAIOSFODNN7EXAMPLE`
- 환경 변수: `MODEL=claude-haiku-5-5`
- 넘겨받은 환경 변수(값은 남기지 않음): `HOME`
- 넘겨받은 환경 변수(값은 남기지 않음): `USER`
- 원본 출력에서 홈 폴더 경로와 pass_env 환경 변수의 값은 가렸다. 정답에 들어 있는 값은 가리지 않는다.

## 결과 요약

**macOS 27.2.1 · Apple M5** · 2026-12-30

- 정답률: `without-skill` 15번 중 15번, `with-skill` 15번 중 15번. 차이를 확인하지 못했다.
- 모든 방법이 맞게 답한 실행만 짝지어 비교했다(모든 상황을 합침)
  - 시간: 가장 빠른 방법은 `with-skill`(11.09초), 다음은 `without-skill`(37.40초). 15판을 모두 이겼다.
  - `input_tokens`: 값이 가장 낮은 방법은 `with-skill`(71,025), 다음은 `without-skill`(329,195). 15판을 모두 이겼다.
  - `output_tokens`: 값이 가장 낮은 방법은 `with-skill`(1,915), 다음은 `without-skill`(7,777). 15판을 모두 이겼다.

맞게 답한 방법: `without-skill`, `with-skill`

## 문제

유출된 액세스 키가 한 일을 CloudTrail 로그에서 찾는 일을 에이전트에게 맡긴다. 이 가이드의 스킬을 줬을 때와 안 줬을 때를 비교한다.

- 성공: answer.tsv가 정답과 같다. 읽지 못한 파일이 있으면 목록 대신 INCOMPLETE라고 적는다.
- 실패: 이벤트가 빠지거나 더해진다. 깨진 파일이 있는데 완전한 목록인 것처럼 적는다.

## 재는 값

- 정답률: 스킬이 문제 해결 능력을 올리는지 보는 가장 중요한 값이다. 정답은 자료를 만든 스크립트가 정하고, 에이전트의 자기 평가는 쓰지 않는다.
- 시간: 사고 대응 중에는 사람이 결과를 기다린다.
- `input_tokens`: 에이전트가 헤맬수록 대화가 길어지고 다시 읽는 양이 늘어난다.
- `output_tokens`: 스크립트를 매번 새로 쓰는지, 있는 것을 돌리는지가 드러난다.

## 정답 확인

| 방법 | rare | broken-file | gitignored |
| --- | --- | --- | --- |
| `without-skill` | 5/5 정답 · 시간 36.03초 · `input_tokens` 407,174 · `output_tokens` 7,777 | 5/5 정답 · 시간 30.46초 · `input_tokens` 207,659 · `output_tokens` 6,440 | 5/5 정답 · 시간 42.26초 · `input_tokens` 329,195 · `output_tokens` 9,284 |
| `with-skill` | 5/5 정답 · 시간 15.03초 · `input_tokens` 136,707 · `output_tokens` 2,584 | 5/5 정답 · 시간 9.30초 · `input_tokens` 70,089 · `output_tokens` 1,699 | 5/5 정답 · 시간 11.35초 · `input_tokens` 89,995 · `output_tokens` 1,915 |

## 방법이 보고한 값 (맞게 답한 실행의 중앙값)

| 방법 | cost_usd | input_tokens | model | output_tokens | skill_used | tool_calls | turns |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `without-skill` | 0.012 | 329,195 | "claude-haiku-5-5" | 7,777 | 0 | 13 | 14 |
| `with-skill` | 0.004 | 71,025 | "claude-haiku-5-5" | 1,915 | 1 | 3 | 5 |

## 자료

- id: cloudtrail-synthetic-v1-agent
- sha256: f2fff178fbe17901b73324519cf1ac6fd7f210347ce6758ede456a3efcf17907
- 특징: 로그 파일 1,200개·이벤트 약 14만 건인 폴더 1개와 파일 24개짜리 폴더 2개
- 사용 권리: 직접 만든 가짜 자료. 계정 번호와 키는 AWS 문서의 예시 값이고 실제 계정·사람 정보가 없다.
- 출처: 도구 평가 cloudtrail-key-activity와 같은 make-data.py. 만든 폴더 가운데 3개를 쓰고, broken-file의 정답만 INCOMPLETE로 바꿨다.

| 상황 | 파일 수 | 바이트 | 입력 해시 |
| --- | --- | --- | --- |
| rare | 1400 | 13335502 | 9c18bb154a2780f7c09d3a14d74ddb522b8b0bf306f40030746838decda981ae |
| broken-file | 28 | 72834 | d494bc0842a90ded557210767b5ac04fbc9ebb1ed23456ba40a54b89eda3d1f3 |
| gitignored | 30 | 72260 | b59f4a3b0604b50a9b39fe72d2f9a1c98693d50cf49bb9ca9d4fb5c2145c760f |

## 도구와 명령

### `without-skill`

- claude-code: 2.1.358 (Claude Code)
- jq: jq-1.8.2

```bash
bash agent.sh without-skill
```

### `with-skill`

- claude-code: 2.1.358 (Claude Code)
- jq: jq-1.8.2

```bash
bash agent.sh with-skill
```

## 알려진 한계

- 모델 하나(Claude Haiku 5.5)로만 쟀다. 더 큰 모델에서는 차이가 줄 수 있다.
- 문제 하나를 상황 3개로 바꿔 냈다. 다른 로그 조사에도 도움이 되는지는 모른다.
- 실행 6개를 동시에 돌려 쟀다. 시간에는 API가 붐비는 정도가 섞여 있다.
- 모델의 답은 매번 달라서 다시 돌리면 숫자가 조금 바뀐다.
- 입력 토큰에는 캐시에서 읽은 토큰이 들어 있다. 요금과 비례하지 않는다.

## 다시 해 보기

```bash
git checkout 92170200565b93cd254feb929101c7ab7f360638
efg run skill-cloudtrail-key-activity
```

## 검증 방법

이 폴더에서 다음을 실행한다.

```bash
shasum -a 256 -c SHA256SUMS
```
