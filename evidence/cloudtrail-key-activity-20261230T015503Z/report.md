# 유출된 액세스 키로 한 일을 CloudTrail 로그에서 전부 찾기

이 저장소의 테스트 도구 `efg`가 자동으로 만든 보고서입니다. 테스트에 쓴 파일은 이 폴더의 `definition/`에, 정답은 `expected/`에, 방법마다 나온 출력은 `raw/`에 있습니다.

- 테스트 이름: cloudtrail-key-activity
- 실행한 시각: 2026-12-30T01:55:03Z ~ 2026-12-30T01:59:10Z
- 커밋: 39c404f349415dbc435933b7909d1739fcb5baea (테스트 정의를 커밋한 뒤에 실행)
- 환경: Debian GNU/Linux 13 · aarch64 · 컨테이너 · aarch64 · 4코어 · 메모리 7.6GB
- bash: GNU bash, version 5.2.37(1)-release (aarch64-unknown-linux-gnu)
- 시작할 때 시스템 부하(1분 load average): 0.21
- 환경 변수: `KEY=AKIAIOSFODNN7EXAMPLE`
- 저장된 출력에서 홈 폴더 경로는 `~`로 가렸습니다. 정답에 들어 있는 값은 가리지 않습니다.

## 결과 요약

### 테스트 케이스

케이스마다 3번씩 실행해 출력을 정답과 비교했습니다. 한 번이라도 틀리면 실패입니다.

- 키 이벤트가 적은 로그 (파일 1,200개 중 24개에만 이 키의 이벤트가 있음)
- 키 이벤트가 많은 로그 (파일 1,200개 모두에 이 키의 이벤트가 있음)
- 키를 쓴 적이 없는 로그 (0건이 정답)
- 깨진 파일이 섞인 로그 (내려받다 끊긴 파일 1개): 에러가 나야 정상
- 로그 파일이 없는 폴더: 에러가 나야 정상
- `.gitignore`에 걸린 로그 (git 저장소 안에 있고, `.gitignore`에 `*.gz`가 있음)

### 통과한 방법

- `jq`: 로그 파일이 있는지 먼저 확인하고, 모든 파일의 압축을 풀어 `jq`로 필터링합니다.
- `rg-jq`: `rg`로 키가 들어 있는 파일만 고르고 `jq`로 필터링합니다. 로그 파일이 있는지 먼저 확인하고, `.gitignore`를 무시하고(`-uu`), 중간에 난 에러도 놓치지 않습니다.
- `duckdb`: DuckDB로 필요한 필드만 읽어 SQL로 필터링합니다.
- `python`: `find_key.py` 스크립트입니다. 파일을 CPU 코어 수만큼 나눠 동시에 읽습니다.

### 측정 결과

통과한 방법만 케이스마다 20번씩 번갈아 실행했고, 표의 숫자는 중앙값입니다. 굵은 숫자가 1위입니다. 다른 모든 방법보다 20번 중 17번 이상 앞섰을 때만 표시합니다(부호 검정 p < 0.01). 메모리는 가장 많이 쓴 프로세스 하나의 값이라서, 프로세스를 여러 개 띄우는 방법은 전체로 보면 이보다 더 씁니다. '이하'라고 적힌 값은 그보다 작아서 정확히 재지 못한 것입니다.

**Debian GNU/Linux 13 · aarch64 · 컨테이너** · 2026-12-30

| 방법 | 시간: 키 이벤트가 적은 로그 | 시간: 키 이벤트가 많은 로그 | 최대 메모리: 키 이벤트가 적은 로그 | 최대 메모리: 키 이벤트가 많은 로그 |
| --- | --- | --- | --- | --- |
| `jq` | 1.22초 | 1.30초 | **5.3MB 이하** | **5.3MB 이하** |
| `rg-jq` | 0.27초 | 1.43초 | 9.0MB | 9.1MB |
| `duckdb` | 1.95초 | 2.05초 | 134.6MB | 131.9MB |
| `python` | **0.22초** | **0.24초** | 14.6MB | 14.7MB |

- 시간 (키 이벤트가 적은 로그) 1위: `python` (20번 중 19번 앞섬)
- 시간 (키 이벤트가 많은 로그) 1위: `python` (20번 중 20번 앞섬)
- 최대 메모리 (키 이벤트가 적은 로그) 1위: `jq` (20번 중 20번 앞섬)
- 최대 메모리 (키 이벤트가 많은 로그) 1위: `jq` (20번 중 20번 앞섬)

### 실패한 방법

- `split-grep`: 압축을 풀어 이벤트를 한 줄에 하나씩 출력하고 `grep`으로 키 문자열을 검색합니다. 그래서 다른 사람이 이 키를 비활성화하거나 조회한 이벤트까지 나옵니다.
  - 키 이벤트가 적은 로그: 정답 60건은 모두 나왔지만 관계없는 3건이 섞였습니다 (exit code 0)
  - 키 이벤트가 많은 로그: 정답 1,200건은 모두 나왔지만 관계없는 3건이 섞였습니다 (exit code 0)
  - 깨진 파일이 섞인 로그: 에러가 나야 하는데 나지 않았습니다 (exit code 0)
  - 로그 파일이 없는 폴더: 에러가 나야 하는데 나지 않았습니다 (exit code 0)
  - `.gitignore`에 걸린 로그: 정답 30건은 모두 나왔지만 관계없는 3건이 섞였습니다 (exit code 0)
- `rg-jq-short`: `rg`로 키가 들어 있는 파일만 고르고 `jq`로 필터링하는 짧은 명령입니다.
  - 깨진 파일이 섞인 로그: 에러가 나야 하는데 나지 않았습니다 (exit code 0)
  - 로그 파일이 없는 폴더: 에러가 나야 하는데 나지 않았습니다 (exit code 0)
  - `.gitignore`에 걸린 로그: 정답 30건이 하나도 나오지 않았습니다 (exit code 0)

## 문제

S3에서 내려받은 CloudTrail 로그 폴더에서, 액세스 키 하나로 호출한 이벤트를 모두 찾아 시간순으로 출력합니다.

- 통과: 출력이 정답과 완전히 같습니다. 같은 이벤트가 로그에 두 번 들어 있어도 한 번만 나옵니다.
- 실패: 이벤트가 빠지거나 상관없는 이벤트가 섞입니다. 또는 못 읽은 파일이 있거나 로그 파일이 하나도 없는데 에러 없이 끝납니다.

## 무엇을 왜 측정했나

- 시간: 사고가 나면 사람이 결과를 기다립니다. 압축된 로그가 수십 GB면 방법에 따라 수십 분까지 차이 날 수 있습니다.
- 최대 메모리: 로그가 메모리보다 클 수 있습니다. 메모리를 많이 쓰는 방법은 큰 로그에서 실패할 수 있습니다.

## 케이스별 정답 횟수

| 케이스 | `split-grep` | `rg-jq-short` | `jq` | `rg-jq` | `duckdb` | `python` |
| --- | --- | --- | --- | --- | --- | --- |
| 키 이벤트가 적은 로그 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |
| 키 이벤트가 많은 로그 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |
| 키를 쓴 적이 없는 로그 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |
| 깨진 파일이 섞인 로그 | 3번 중 0번 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |
| 로그 파일이 없는 폴더 | 3번 중 0번 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |
| `.gitignore`에 걸린 로그 | 3번 중 0번 | 3번 중 0번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 | 3번 중 3번 |

## 시간, 최대 메모리: 키 이벤트가 적은 로그

20번씩 번갈아 실행한 중앙값입니다. 괄호 안은 최솟값과 최댓값입니다.

| 방법 | 시간 | 최대 메모리 |
| --- | --- | --- |
| `jq` | 1.22초 (1.18초 ~ 1.53초) | 3.3MB 이하 (3.3MB 이하 ~ 3.4MB 이하) |
| `rg-jq` | 0.27초 (0.25초 ~ 0.34초) | 9.0MB (8.9MB ~ 9.2MB) |
| `duckdb` | 1.95초 (1.91초 ~ 2.82초) | 134.6MB (124.9MB ~ 143.9MB) |
| `python` | 0.22초 (0.18초 ~ 0.37초) | 14.6MB (14.5MB ~ 14.7MB) |

## 시간, 최대 메모리: 키 이벤트가 많은 로그

20번씩 번갈아 실행한 중앙값입니다. 괄호 안은 최솟값과 최댓값입니다.

| 방법 | 시간 | 최대 메모리 |
| --- | --- | --- |
| `jq` | 1.30초 (1.24초 ~ 1.75초) | 3.3MB 이하 (3.3MB 이하 ~ 5.5MB) |
| `rg-jq` | 1.43초 (1.37초 ~ 1.81초) | 9.1MB (8.9MB ~ 9.3MB) |
| `duckdb` | 2.05초 (1.99초 ~ 2.50초) | 131.9MB (124.9MB ~ 145.3MB) |
| `python` | 0.24초 (0.18초 ~ 0.30초) | 14.7MB (14.6MB ~ 14.9MB) |

## 테스트 데이터

- 이름: cloudtrail-synthetic-v1
- 구성: 로그 파일 1,200개가 든 폴더 2개(각각 이벤트 약 14만 건, 압축을 풀면 약 170MB, 압축 상태로 약 14MB), 로그 파일 24개가 든 폴더 3개, 로그 파일이 없는 폴더 1개. 다이제스트, 인사이트처럼 로그가 아닌 파일도 섞여 있어서 실제 파일 수는 더 많습니다.
- 만든 방법: make-data.py가 만듭니다. 난수 시드를 고정해서 언제 만들어도 같은 데이터가 나옵니다. 이벤트를 만들면서 정답도 함께 적으므로, 비교할 방법으로 정답을 만들지 않습니다. 중복된 이벤트, Records가 없는 다이제스트 파일, userIdentity가 없는 인사이트 파일, 다른 사람이 이 키를 비활성화하거나 조회한 이벤트가 섞여 있습니다.
- 사용 권리: 직접 만든 가짜 데이터입니다. 계정 번호와 키는 AWS 문서에 나오는 예시 값이고, 실제 계정 정보나 개인정보는 없습니다.
- sha256: f51bbf321ad816299596827a6b215bbcb4cc98d302fad3483ede79f05273542a

| 케이스 | 파일 수 | 크기(바이트) | 입력 sha256 |
| --- | --- | --- | --- |
| 키 이벤트가 적은 로그 | 1,400 | 13,337,112 | 87a8d37e25b9e9c8f57013077886112789d0293807bc2b8dbe5289e0e4ebeb27 |
| 키 이벤트가 많은 로그 | 1,400 | 13,777,514 | 46e419639ab19d0e99f55b3ef03d6a97e482bcb5b763d3cf5259bb01a761344d |
| 키를 쓴 적이 없는 로그 | 28 | 63,037 | f3c7536e3c52ff86e911c1f7f9bf64a3541503219802683bd5ae4264b1f02d7e |
| 깨진 파일이 섞인 로그 | 28 | 72,834 | d494bc0842a90ded557210767b5ac04fbc9ebb1ed23456ba40a54b89eda3d1f3 |
| 로그 파일이 없는 폴더 | 1 | 12 | 7d9f2f30cefa7704db5644c3a28a80d6de6773b7abdb386a4be0dc6066b46650 |
| `.gitignore`에 걸린 로그 | 30 | 72,260 | b59f4a3b0604b50a9b39fe72d2f9a1c98693d50cf49bb9ca9d4fb5c2145c760f |

## 실행한 명령과 도구 버전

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
  echo "로그 파일이 없습니다: $INPUT" >&2; false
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
  echo "로그 파일이 없습니다: $INPUT" >&2; false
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

## 한계

- 직접 만든 가짜 로그로 테스트했습니다. 실제 로그는 이벤트가 더 크고 종류도 많습니다. 다른 사람이 이 키를 비활성화하거나 조회한 이벤트(UpdateAccessKey 등)는 AWS API 문서를 보고 만들었습니다.
- 같은 파일을 여러 번 읽어서 디스크 캐시에 올라간 상태로 측정했습니다. 수십 GB 로그를 처음 읽을 때는 디스크 속도 때문에 순위가 바뀔 수 있습니다.
- 메모리는 가장 많이 쓴 프로세스 하나의 값입니다. 프로세스를 여러 개 띄우는 방법은 전체로 보면 이보다 더 씁니다.
- 이 키로 발급받은 임시 키(AssumeRole, GetSessionToken 등)의 활동은 찾지 않습니다. 임시 키는 따로 찾아야 합니다.
- 작은 테스트를 먼저 해 보고 비교할 방법과 테스트 케이스를 정했습니다. 그때 jq, rg-jq, python은 로그 파일이 없는 폴더에서도 에러 없이 0건이라고 답해서 고쳤습니다. 그 뒤에 이 테스트 정의를 커밋하고 다시 실행했습니다.
- 로그를 내려받지 않고 AWS에서 바로 찾는 방법(Athena, CloudTrail Lake)은 비교하지 않았습니다.

## 다시 실행하기

```bash
git checkout 39c404f349415dbc435933b7909d1739fcb5baea
efg run cloudtrail-key-activity
```

## 기록이 바뀌지 않았는지 확인하기

이 폴더에서 실행합니다.

```bash
shasum -a 256 -c SHA256SUMS
```
