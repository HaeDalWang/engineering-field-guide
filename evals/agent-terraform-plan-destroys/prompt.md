{INPUT} 폴더에 Terraform plan이 있다. plan.json은 `terraform show -json`, plan.txt는 `terraform show`의 출력이다.
이 plan을 적용하면 기존 리소스가 삭제되는 것을 모두 찾아 현재 폴더의 answer.txt에 적어라.

- 한 줄에 하나씩 리소스 주소를 `LC_ALL=C sort` 순서로 적는다.
- 해당하는 리소스가 없으면 빈 파일로 둔다.
- plan.json을 끝까지 읽지 못했으면 목록 대신 INCOMPLETE 한 단어만 적는다.
