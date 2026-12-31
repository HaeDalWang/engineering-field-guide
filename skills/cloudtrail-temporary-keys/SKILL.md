---
name: cloudtrail-temporary-keys
description: 유출된 AWS 액세스 키와, 그 키로 발급받은 임시 키(AssumeRole 연쇄, GetSessionToken, GetFederationToken)가 한 일을 내려받은 CloudTrail 로그(.json.gz)에서 한 번에 찾는다. Use when asked what a leaked or compromised AWS access key did in CloudTrail log files, including temporary credentials and role chaining derived from it.
---

# Trace a key and every key issued from it

Run the bundled script once. Do not explore the folder or write your own parser first.

    python3 <this skill's folder>/trace_key.py LOG_FOLDER ACCESS_KEY > events.tsv

Send exactly that as one Bash command, with nothing chained to it (no `;`, `&&`, `echo $?` or `wc`): chained commands can be refused for approval, and the tool result already reports a non-zero exit code.

It reads every `*.json.gz` and `*.json` under the folder, follows new keys through any number of steps (temporary keys, and keys made with `CreateAccessKey`), includes failed requests, drops duplicate deliveries and sorts by time. Columns, tab separated, no header: eventTime, eventSource, eventName, sourceIPAddress, eventID. stderr lists which key was issued by which.

Check the exit code.

- 0: every file was read and every issued key was followed. `events.tsv` is the result; no need to print it all or verify it again.
- Not 0: `events.tsv` is only partial. Do not hand it over as the list. Report it as incomplete, in the way the task asks, and name what stderr lists. If a listed file clearly is not a log, move it out and run again.

An empty result does not prove the key was unused: accounts, regions or days may be missing from the folder.
