# 테스트를 시작하기 전에 모델이 응답하는지 확인하고, 응답한 모델의 이름을 적는다.
# 사용량 한도에 걸렸거나 로그인이 안 된 상태로 시작하면 모든 실행이 실패로 기록되기 때문이다.
claude --model "$MODEL" --setting-sources project --strict-mcp-config --tools "" \
  --no-session-persistence --output-format json -p "Reply with ok" </dev/null | jq -er '.modelUsage | keys[0]'
