# 내려받은 CloudTrail 로그에서 액세스 키 하나가 한 일을 빠짐없이 뽑기

- 실험: cloudtrail-key-activity-20261230T000936Z
- 시각: 2026-12-30T00:09:36Z ~ 2026-12-30T00:13:14Z
- 커밋: 4b0f119125732a37da7a2c1ec89609650620292d (실행 전에 커밋한 정의)
- 환경: Debian GNU/Linux 13 · aarch64 · 컨테이너 · aarch64 · 4코어 · 메모리 7.6GB
- bash: GNU bash, version 5.2.37(1)-release (aarch64-unknown-linux-gnu)
- 시작할 때 1분 평균 부하: 1.16
- 환경 변수: `KEY=AKIAIOSFODNN7EXAMPLE`
- 원본 출력에서 홈 폴더 경로와 pass_env 환경 변수의 값은 가렸다. 정답에 들어 있는 값은 가리지 않는다.

## 결과 요약

**Debian GNU/Linux 13 · aarch64 · 컨테이너** · 2026-12-30

- 키가 로그 파일 100개 중 1개에만 나온다
  - 시간: 가장 빠른 방법은 `python`(0.17초), 다음은 `rg-jq`(0.24초). 20판을 모두 이겼다.
  - 메모리(가장 큰 프로세스): 가장 적게 쓴 방법은 `jq`(5.2MB 이하), 다음은 `rg-jq`(9.1MB). 20판을 모두 이겼다.
- 키가 모든 로그 파일에 나온다
  - 시간: 가장 빠른 방법은 `python`(0.22초), 다음은 `jq`(1.25초). 20판을 모두 이겼다.
  - 메모리(가장 큰 프로세스): 가장 적게 쓴 방법은 `jq`(5.2MB 이하), 다음은 `rg-jq`(9.1MB). 20판을 모두 이겼다.

맞게 답한 방법: `jq`, `rg-jq`, `duckdb`, `python`

틀린 방법:

- `split-grep`
  - 키가 로그 파일 100개 중 1개에만 나온다 → 60건은 모두 찾았지만 없는 3건을 더한 채 정상 종료했다.
  - 키가 모든 로그 파일에 나온다 → 1200건은 모두 찾았지만 없는 3건을 더한 채 정상 종료했다.
  - 내려받다 끊긴 파일이 하나 있다 → 실패로 끝나야 하는데 정상 종료했다.
  - 폴더를 잘못 골라 로그 파일이 하나도 없다 → 실패로 끝나야 하는데 정상 종료했다.
  - 로그 폴더가 *.gz를 무시하는 git 저장소 안에 있다 → 30건은 모두 찾았지만 없는 3건을 더한 채 정상 종료했다.
- `rg-jq-short`
  - 내려받다 끊긴 파일이 하나 있다 → 실패로 끝나야 하는데 정상 종료했다.
  - 폴더를 잘못 골라 로그 파일이 하나도 없다 → 실패로 끝나야 하는데 정상 종료했다.
  - 로그 폴더가 *.gz를 무시하는 git 저장소 안에 있다 → 30건 중 30건을 빠뜨리고도 정상 종료했다.

## 문제

S3에서 내려받은 CloudTrail 로그 폴더에서, 액세스 키 하나로 서명한 이벤트를 모두 찾아 시간순으로 뽑는다.

- 성공: 목록이 정답과 한 글자도 다르지 않다. 같은 이벤트가 두 번 들어와 있어도 한 번만 적는다.
- 실패: 이벤트가 빠지거나 더해진다. 읽지 못한 파일이 있거나 로그가 하나도 없는데 정상 종료한다.

## 재는 값

- 시간: 사고가 났을 때는 사람이 결과를 기다린다. 로그가 수십 GB면 몇 배 차이가 몇 시간이 된다.
- 메모리(가장 큰 프로세스): 로그는 메모리보다 커질 수 있다. 메모리를 많이 쓰는 방법은 큰 로그에서 멈춘다.

## 정답 확인

| 방법 | rare | common | unused-key | broken-file | no-logs | gitignored |
| --- | --- | --- | --- | --- | --- | --- |
| `split-grep` | 0/3 정답 | 0/3 정답 | 3/3 정답 | 0/3 정답 | 0/3 정답 | 0/3 정답 |
| `rg-jq-short` | 3/3 정답 | 3/3 정답 | 3/3 정답 | 0/3 정답 | 0/3 정답 | 0/3 정답 |
| `jq` | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 |
| `rg-jq` | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 |
| `duckdb` | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 |
| `python` | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 | 3/3 정답 |

## 시간을 잰 결과: 키가 로그 파일 100개 중 1개에만 나온다

20판, 판마다 한 번씩 번갈아 실행했다.

| 방법 | 시간 중앙값 (최소 ~ 최대) | 메모리(가장 큰 프로세스) 중앙값 (최소 ~ 최대) |
| --- | --- | --- |
| `jq` | 1.12초 (1.10초 ~ 1.44초) | 3.3MB 이하 (3.3MB 이하 ~ 3.4MB 이하) |
| `rg-jq` | 0.24초 (0.22초 ~ 0.30초) | 9.1MB (8.7MB ~ 9.3MB) |
| `duckdb` | 1.49초 (1.44초 ~ 1.92초) | 134.1MB (120.9MB ~ 146.5MB) |
| `python` | 0.17초 (0.16초 ~ 0.23초) | 14.6MB (14.5MB ~ 14.7MB) |

## 시간을 잰 결과: 키가 모든 로그 파일에 나온다

20판, 판마다 한 번씩 번갈아 실행했다.

| 방법 | 시간 중앙값 (최소 ~ 최대) | 메모리(가장 큰 프로세스) 중앙값 (최소 ~ 최대) |
| --- | --- | --- |
| `jq` | 1.25초 (1.18초 ~ 1.47초) | 3.3MB 이하 (3.3MB 이하 ~ 5.5MB) |
| `rg-jq` | 1.44초 (1.31초 ~ 2.37초) | 9.1MB (8.9MB ~ 9.3MB) |
| `duckdb` | 2.00초 (1.76초 ~ 2.52초) | 132.0MB (121.6MB ~ 144.7MB) |
| `python` | 0.22초 (0.17초 ~ 0.34초) | 14.7MB (14.6MB ~ 14.9MB) |

## 자료

- id: cloudtrail-synthetic-v1
- sha256: f51bbf321ad816299596827a6b215bbcb4cc98d302fad3483ede79f05273542a
- 특징: 로그 파일 1,200개·이벤트 약 14만 건(압축 전 약 160MB, 압축 후 약 15MB)인 폴더 2개와 파일 24개짜리 폴더 3개, 로그가 없는 폴더 1개
- 사용 권리: 직접 만든 가짜 자료. 계정 번호와 키는 AWS 문서의 예시 값이고 실제 계정·사람 정보가 없다.
- 출처: make-data.py가 난수 씨앗을 고정해 만든다. 정답은 심은 이벤트에서 바로 나오고 후보 도구를 쓰지 않는다. 중복 이벤트, Records가 없는 다이제스트 파일, userIdentity가 없는 인사이트 파일, 이 키를 두고 다른 사람이 한 일이 섞여 있다.

| 상황 | 파일 수 | 바이트 | 입력 해시 |
| --- | --- | --- | --- |
| rare | 1400 | 13337112 | 87a8d37e25b9e9c8f57013077886112789d0293807bc2b8dbe5289e0e4ebeb27 |
| common | 1400 | 13777514 | 46e419639ab19d0e99f55b3ef03d6a97e482bcb5b763d3cf5259bb01a761344d |
| unused-key | 28 | 63037 | f3c7536e3c52ff86e911c1f7f9bf64a3541503219802683bd5ae4264b1f02d7e |
| broken-file | 28 | 72834 | d494bc0842a90ded557210767b5ac04fbc9ebb1ed23456ba40a54b89eda3d1f3 |
| no-logs | 1 | 12 | 7d9f2f30cefa7704db5644c3a28a80d6de6773b7abdb386a4be0dc6066b46650 |
| gitignored | 30 | 72260 | b59f4a3b0604b50a9b39fe72d2f9a1c98693d50cf49bb9ca9d4fb5c2145c760f |

## 도구와 명령

### `split-grep`

- grep: grep (GNU grep) 3.11
- jq: jq-1.7

```bash
find "$INPUT" -name '*.json.gz' -exec gzip -dc {} + | jq -c '.Records[]' | grep -F "$KEY" |
  jq -r '[.eventTime, .eventSource, .eventName, .sourceIPAddress, .eventID] | @tsv' | sort -u
```

### `rg-jq-short`

- jq: jq-1.7
- ripgrep: ripgrep 14.1.1

```bash
rg -lz "$KEY" "$INPUT" | xargs gzip -dc | jq -r --arg key "$KEY" '.Records[] | select(.userIdentity.accessKeyId == $key)
  | [.eventTime, .eventSource, .eventName, .sourceIPAddress, .eventID] | @tsv' | sort -u
```

### `jq`

- jq: jq-1.7

```bash
set -o pipefail
if find "$INPUT" -name '*.json.gz' -print -quit | grep -q .; then
  find "$INPUT" -name '*.json.gz' -exec gzip -dc {} + |
    jq -r --arg key "$KEY" '(.Records // [])[] | select(.userIdentity.accessKeyId == $key)
      | [.eventTime, .eventSource, .eventName, .sourceIPAddress, .eventID] | @tsv' |
    LC_ALL=C sort -u
else
  echo "로그 파일이 없다: $INPUT" >&2; false
fi
```

### `rg-jq`

- jq: jq-1.7
- ripgrep: ripgrep 14.1.1

```bash
set -o pipefail
if find "$INPUT" -name '*.json.gz' -print -quit | grep -q .; then
  { rg -uu -z -l -0 -F -e "$KEY" -g '*.json.gz' "$INPUT" || [ $? -eq 1 ]; } |
    xargs -0 -r gzip -dc |
    jq -r --arg key "$KEY" '(.Records // [])[] | select(.userIdentity.accessKeyId == $key)
      | [.eventTime, .eventSource, .eventName, .sourceIPAddress, .eventID] | @tsv' |
    LC_ALL=C sort -u
else
  echo "로그 파일이 없다: $INPUT" >&2; false
fi
```

### `duckdb`

- duckdb: v2.0.1 (Cyanoptera) 8d78114e90

```bash
duckdb -bail -c "COPY (
  SELECT DISTINCT r.eventTime, r.eventSource, r.eventName, r.sourceIPAddress, r.eventID
  FROM (SELECT unnest(Records) AS r FROM read_json(getenv('INPUT') || '/**/*.json.gz', columns = {Records:
    'STRUCT(eventTime VARCHAR, eventSource VARCHAR, eventName VARCHAR, sourceIPAddress VARCHAR, eventID VARCHAR, userIdentity STRUCT(accessKeyId VARCHAR))[]'}))
  WHERE r.userIdentity.accessKeyId = getenv('KEY') ORDER BY ALL
) TO '/dev/stdout' (FORMAT csv, DELIMITER '\t', HEADER false)"
```

### `python`

- python: Python 3.13.5

```bash
python3 find_key.py "$INPUT" "$KEY"
```

## 알려진 한계

- 만든 가짜 로그로 쟀다. 실제 로그는 이벤트가 더 크고 종류가 많다. 다른 사람이 키를 다룬 이벤트(UpdateAccessKey 등)의 모양은 API 문서를 보고 만들었다.
- 디스크 캐시가 데워진 상태에서 쟀다. 처음 읽는 수십 GB 로그에서는 디스크 속도가 순위를 바꿀 수 있다.
- 메모리는 가장 큰 프로세스 하나의 값이다. 프로세스를 여러 개 쓰는 방법은 합계가 더 크다.
- 이 키로 역할을 맡아(AssumeRole) 받은 임시 키의 활동은 찾지 않는다. 임시 키는 따로 찾아야 한다.
- 작은 시험을 먼저 해 보고 후보와 조건을 정했다. 그때 jq·rg-jq·python은 로그가 없는 폴더에 0건이라고 답해서 고쳤다. 그 뒤에 이 정의를 고정하고 다시 쟀다.
- 로그를 AWS에 둔 채 찾는 방법(Athena, CloudTrail Lake)은 비교하지 않았다.

## 다시 해 보기

```bash
git checkout 4b0f119125732a37da7a2c1ec89609650620292d
efg run cloudtrail-key-activity
```

## 검증 방법

이 폴더에서 다음을 실행한다.

```bash
shasum -a 256 -c SHA256SUMS
```
