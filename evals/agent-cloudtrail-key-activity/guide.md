# 유출된 액세스 키로 한 일을 CloudTrail 로그에서 전부 찾기

## 문제

액세스 키가 유출됐습니다. S3에서 내려받은 CloudTrail 로그(`.json.gz`)에서 그 키로 한 일을 빠짐없이 찾아 보고해야 합니다. 급하게 짠 한 줄 명령은 일부를 놓쳐도 에러가 나지 않습니다.

## 준비

- CloudTrail 로그를 `aws s3 sync` 등으로 폴더째 내려받습니다. 하위 폴더까지 모두 읽으므로 받은 그대로 두면 됩니다. 파일을 옮기거나 압축을 풀 필요가 없습니다.
- `python3`이 필요하고, 추가 라이브러리는 필요 없습니다. 결과를 한 번 더 확인하는 명령에는 `jq`도 필요합니다.

## 입력

`INPUT`에 로그 폴더 경로를, `KEY`에 액세스 키 ID를 넣습니다. 예: `export INPUT=~/Downloads/cloudtrail KEY=AKIAIOSFODNN7EXAMPLE`

## 실행 방법

### python3 스크립트

[find_key.py](../../skills/cloudtrail-key-activity/find_key.py)를 내려받아 실행합니다. 하위 폴더의 로그까지 모두 읽어서 이 키로 실행한 이벤트만 고르고, 같은 이벤트(eventID가 같은 것)가 두 번 저장돼 있으면 한 번만 남깁니다. 결과를 파일로 저장하려면 끝에 `> events.tsv`를 붙입니다.

```bash
python3 find_key.py "$INPUT" "$KEY"
```

exit code가 0이 아니면 빠진 이벤트가 있을 수 있습니다. 에러 메시지에 나온 파일을 다시 내려받고 처음부터 다시 실행합니다. 로그 파일이 하나도 없을 때도 에러가 납니다.

### jq 명령 (python3이 없거나, 결과를 한 번 더 확인할 때)

`jq`로도 같은 결과가 나옵니다. 못 읽는 파일이 있으면 에러로 끝나지만, 어느 파일인지는 안 나올 수 있습니다.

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

- `set -o pipefail`: 중간 명령이 실패하면 전체를 실패로 처리합니다.
- `find … -print -quit | grep -q .`: 로그 파일이 하나라도 있는지 확인합니다. 없으면 에러로 끝냅니다.
- `(.Records // [])[]`: `Records`가 없는 파일(CloudTrail 다이제스트)이 있어도 에러를 내지 않습니다.
- `LC_ALL=C sort -u`: 시간순으로 정렬하고 중복된 이벤트를 지웁니다.

## 결과 예시

한 줄에 이벤트 하나가 시간순으로 나옵니다. 시각(UTC), 서비스, API 이름, 접속 IP, eventID가 탭으로 구분됩니다.

```text
2026-12-01T04:10:00Z	ec2.amazonaws.com	DescribeInstances	203.0.113.243	2e6c55d5-04fc-b383-0136-62752a087f1a
2026-12-01T04:10:01Z	s3.amazonaws.com	ListBuckets	203.0.113.32	c1ac6adc-fc6a-8c03-0c55-7ba36a964374
2026-12-01T04:10:02Z	iam.amazonaws.com	ListUsers	203.0.113.142	03b763f2-75ff-5cb1-2bdb-82741f54f55a
```

## 결과 확인

실제 로그에는 비교할 정답이 없습니다. 위의 두 방법을 모두 실행해 결과가 같은지 확인합니다. 두 방법은 구현이 완전히 달라서 같은 버그로 똑같이 틀릴 가능성이 낮습니다.

결과가 다르면 먼저 두 명령의 exit code와 에러 메시지를 확인합니다. 깨진 파일이 있으면 다시 내려받고 둘 다 다시 실행합니다.

## 이렇게 하면 틀립니다

- **키 문자열로만 검색**: 다른 사람이 그 키를 비활성화하거나 조회한 이벤트까지 나옵니다. `userIdentity.accessKeyId`가 그 키인 이벤트만 골라야 합니다.
- **`rg`(ripgrep)를 옵션 없이 사용**: `.gitignore`에 있는 파일을 건너뜁니다. 로그 폴더가 git 저장소 안에 있으면 0건이 나올 수 있어서 `-uu`를 붙여야 합니다.
- **`set -o pipefail` 없이 파이프 사용**: 압축을 풀다가 실패해도 마지막 명령만 성공하면 exit code 0이 나옵니다.
- **로그 파일이 있는지 확인하지 않음**: 폴더를 잘못 골라도 에러 없이 0건이 나옵니다.

## 한계

- 이 키로 발급받은 임시 키의 활동은 나오지 않습니다. 결과에 임시 키를 발급받은 이벤트(`AssumeRole`, `AssumeRoot`, `GetSessionToken`, `GetFederationToken`)가 있으면, 원본 로그에서 같은 eventID의 이벤트를 찾아 `responseElements.credentials.accessKeyId`를 확인하고, 그 키로 다시 실행해야 합니다([AWS 문서](https://docs.aws.amazon.com/IAM/latest/UserGuide/cloudtrail-integration.html)). 이 과정은 아직 테스트하지 않았습니다.
- 직접 만든 가짜 로그로 테스트했습니다. 실제 로그는 이벤트가 더 크고 종류도 많습니다.

## 테스트 결과

위에서 소개한 python3 스크립트는 `python`, jq 명령은 `jq`로 나옵니다. 나머지는 비교하려고 함께 테스트한 방법입니다.

<!-- efg eval=cloudtrail-key-activity -->
<!-- /efg -->
