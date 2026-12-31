#!/bin/bash
# 사용법: agent.sh with-skill|without-skill
# 에이전트는 빈 폴더에서 시작한다. 두 쪽의 차이는 .claude/skills 폴더가 있느냐 하나뿐이다.
set -euo pipefail
here=$PWD
work=$(mktemp -d /tmp/agent.XXXXXX)
trap 'rm -rf "$work" "$work.tmp"' EXIT
mkdir "$work.tmp"

if [ "$1" = with-skill ]; then
  mkdir -p "$work/.claude/skills"
  cp -R skill "$work/.claude/skills/cloudtrail-temporary-keys"
fi
prompt=$(sed -e "s|{INPUT}|$INPUT|" -e "s|{KEY}|$KEY|" prompt.md)
# 홈 폴더와 efg의 작업 폴더(정답을 만드는 스크립트와 다른 실행의 답이 있다)는 못 읽는다.
# 로그 폴더는 읽기만 하고, 네트워크는 못 쓴다. Bash를 허용하지 않으면
# 여러 명령을 잇거나 따옴표를 쓴 평범한 명령이 거절되어, 스크립트를 직접 짜는 쪽만 느려진다. 허용해도 샌드박스 안에서만 돈다.
# enableWeakerNestedSandbox가 없으면 Linux 컨테이너 안에서 샌드박스가 뜨지 않는다.
settings=$(jq -n --arg work "${INPUT%/data/*}" --arg input "$INPUT" --arg tmp "$work.tmp" '{
  permissions: {allow: ["Bash", "Read(/\($input)/**)", "Edit(/\($tmp)/**)"]},
  sandbox: {enabled: true, enableWeakerNestedSandbox: true, autoAllowBashIfSandboxed: true, allowUnsandboxedCommands: false,
    filesystem: {denyRead: ["~/", $work], allowRead: [$input], denyWrite: [$input]}}}')

cd "$work"
# 임시 폴더를 실행마다 따로 둔다. 같이 쓰면 다른 실행이 남긴 답을 볼 수 있다.
CLAUDE_CODE_TMPDIR="$work.tmp" CLAUDE_CODE_DISABLE_AUTO_MEMORY=1 claude --model "$MODEL" --setting-sources project --strict-mcp-config \
  --settings "$settings" --tools Bash,Read,Write,Edit,Glob,Grep,Skill \
  --permission-mode acceptEdits --no-session-persistence --output-format stream-json --verbose \
  -p "$prompt" </dev/null >"$here/session.jsonl" || {
  # 사용량 한도처럼 실행 자체가 안 된 이유를 테스트 기록에 남긴다.
  jq -r 'select(.type == "result") | .result' "$here/session.jsonl" >&2
  exit 1
}

cd "$here"
# 무엇을 실행했는지는 stderr로 내보내 테스트 기록에 남긴다. 세션 전체에는 홈 폴더 경로가 있어 남기지 않는다.
jq -r 'select(.type == "assistant") | .message.content[] | select(.type == "tool_use") | "\(.name) \(.input | tojson)"' session.jsonl >&2
jq -s '
  (map(select(.type == "assistant") | .message.content[] | select(.type == "tool_use"))) as $tools |
  (map(select(.type == "result")) | last) as $r |
  ($r.modelUsage | to_entries) as $m |
  { model: ($m | map(.key) | join(",")),
    turns: $r.num_turns,
    tool_calls: ($tools | length),
    skill_used: ($tools | map(select(.name == "Skill")) | length),
    input_tokens: ($m | map(.value.inputTokens + .value.cacheReadInputTokens + .value.cacheCreationInputTokens) | add),
    output_tokens: ($m | map(.value.outputTokens) | add),
    cost_usd: $r.total_cost_usd }' session.jsonl >"$METRICS"
cat "$work/answer.tsv"
