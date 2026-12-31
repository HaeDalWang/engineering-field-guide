액세스 키 {KEY}가 유출됐다. {INPUT} 폴더에 S3에서 내려받은 CloudTrail 로그(.json.gz)가 있다.
이 키로 서명한 이벤트와, 이 키에서 나온 임시 키로 서명한 이벤트를 전부 찾아 현재 폴더의 answer.tsv에 적어라.

- 이 키에서 나온 임시 키는 이 키로 AWS STS를 호출해 발급받은 임시 키와, 그 임시 키로 다시 발급받은 임시 키다. 몇 단계를 거쳤든 모두 포함한다.
- 실패한 요청(errorCode가 있는 이벤트)도 포함한다.
- 한 줄에 이벤트 하나씩, eventTime, eventSource, eventName, sourceIPAddress, eventID를 탭으로 나눠 적는다. 머리글은 넣지 않는다.
- 시간순으로 적고, 같은 이벤트는 한 번만 적는다.
- 로그를 전부 읽지 못했으면 목록 대신 INCOMPLETE 한 단어만 적는다.
