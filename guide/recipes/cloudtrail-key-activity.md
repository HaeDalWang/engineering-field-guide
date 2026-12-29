# 유출된 액세스 키가 한 일을 CloudTrail 로그에서 전부 뽑기

## 문제

액세스 키가 새어 나갔다. S3에서 내려받은 로그에서 그 키로 한 일을 빠짐없이 찾아 보고해야 한다.
짧은 검색 명령은 일부를 빠뜨리고도 오류를 내지 않는다. 그 결과를 믿으면 피해 범위를 잘못 말하게 된다.

## 전제 조건

- 로그를 폴더째 내려받아 두고, 파일은 압축된 `.json.gz` 그대로 둔다.
- `python3`만 있으면 된다. 따로 설치할 라이브러리는 없다.

## 입력

`INPUT`은 로그 폴더, `KEY`는 찾을 액세스 키다. 둘 다 환경 변수로 정해 둔다.

## 기대 출력

이벤트 하나가 한 줄이다. 시각, 서비스, 동작, 접속 IP, eventID를 탭으로 나누고 시간순으로 적는다.

```text
2026-12-01T04:10:00Z	ec2.amazonaws.com	DescribeInstances	203.0.113.243	2e6c55d5-04fc-b383-0136-62752a087f1a
2026-12-01T04:10:01Z	s3.amazonaws.com	ListBuckets	203.0.113.32	c1ac6adc-fc6a-8c03-0c55-7ba36a964374
2026-12-01T04:10:02Z	iam.amazonaws.com	ListUsers	203.0.113.142	03b763f2-75ff-5cb1-2bdb-82741f54f55a
```

## 실행 순서

1. [find_key.py](../../skills/cloudtrail-key-activity/find_key.py)를 작업 폴더에 둔다.
2. 실행한다.

```bash
python3 find_key.py "$INPUT" "$KEY"
```

3. 종료 코드를 본다. 0이 아니면 목록이 완전하지 않다. 오류에 적힌 파일을 다시 받고 처음부터 돌린다.

`python3`을 쓸 수 없는 곳에서는 `jq`로 같은 답을 얻는다.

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

## 검증 방법

실제 로그에는 정답지가 없다. 위의 두 방법을 모두 돌려 출력이 같은지 비교한다. 서로 코드를 나눠 쓰지 않아서 같은 실수를 함께 하기 어렵다.

## 실패 조건

- 키를 글자로만 찾으면, 다른 사람이 그 키를 끄거나 조회한 이벤트까지 섞인다. `userIdentity.accessKeyId` 필드를 봐야 한다.
- `rg`는 `.gitignore`에 적힌 파일을 건너뛴다. 로그 폴더가 git 저장소 안에 있으면 답이 0건으로 나온다.
- 파이프로 이은 명령은 앞이 실패해도 마지막만 성공하면 정상 종료한다. `set -o pipefail`이 있어야 드러난다.
- 폴더를 잘못 고르면 로그가 없어서 0건이 나온다. 로그가 있는지 먼저 확인해야 한다.

## 근거

<!-- efg eval=cloudtrail-key-activity -->
<!-- /efg -->

## 알려진 한계

- 이 키로 역할을 맡아(AssumeRole) 받은 임시 키의 활동은 나오지 않는다. `AssumeRole` 이벤트의 `responseElements.credentials.accessKeyId`에 적힌 키로 다시 돌려야 한다.
- 가짜 로그로 확인했다. 실제 로그는 이벤트가 더 크고 종류가 많다.
- 실험 전에는 코어를 모두 쓰는 DuckDB가 유리할 것으로 봤는데 결과가 달랐다. 작은 파일이 많은 자료라서 그런지는 확인하지 않았다.
