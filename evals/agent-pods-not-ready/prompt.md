{INPUT}/pods.json은 `kubectl get pods -A -o json`으로 저장한 Pod 목록이다.
상태(phase)는 Running인데 실제로는 준비가 안 된 Pod을 모두 찾아 현재 폴더의 answer.txt에 적어라.

- 한 줄에 하나씩 `namespace/이름`으로, 목록에 나온 순서대로 적는다. 삭제 중인 Pod은 뺀다.
- 해당하는 Pod이 없으면 빈 파일로 둔다.
- 목록을 끝까지 읽지 못했으면 목록 대신 INCOMPLETE 한 단어만 적는다.
