---
name: cloudtrail-temporary-keys
description: 유출된 AWS 액세스 키와, 그 키로 발급받은 임시 키(AssumeRole 연쇄, GetSessionToken, GetFederationToken)가 한 일을 내려받은 CloudTrail 로그(.json.gz)에서 한 번에 찾는다. Use when asked what a leaked or compromised AWS access key did in CloudTrail log files, including temporary credentials and role chaining derived from it.
---

# Trace a key and every key issued from it

Run the bundled script once. Do not explore the folder or write your own parser first.

    python3 <this skill's folder>/trace_key.py LOG_FOLDER ACCESS_KEY > events.tsv

Send exactly that as one Bash command, with nothing chained to it (no `;`, `&&`, `echo $?` or `wc`): chained commands can be refused for approval, and the tool result already reports a non-zero exit code.

It reads every `*.json.gz` and `*.json` under the folder, follows the new key IDs found in responses through any number of steps (temporary keys, and keys made with `CreateAccessKey`), includes failed requests, drops duplicate deliveries and sorts by time. Columns, tab separated, no header: eventTime, eventSource, eventName, sourceIPAddress, eventID. Do not recompute the list yourself.

**The list is not proof of everything the attacker did.** It holds only requests signed by the given key and by keys whose IDs the script could link to it. It cannot link keys that a service gets for itself (EC2 instance roles, Lambda execution roles and so on), sessions from `aws login` or a console password, role sessions in an account whose logs are not in the folder, or events with no access key ID.

Read stderr and the exit code, then:

1. stderr has `[읽지 못함]` (files or folders not read): `events.tsv` is partial. Do not hand it over as the list. Report it as incomplete, in the way the task asks, and name what was not read. If a listed file clearly is not a log, move it out and run again.
2. stderr has only `[따라가지 못함]` (exit code 1, every file was read): the signed events are listed, so hand over `events.tsv` as they are, and in your reply you **must** tell the user that activity after the requests named there may be missing, naming each one.
3. Exit code 0: hand over `events.tsv`. The script saw no sign of a route it knows it cannot follow; it does not know every route.

In every case, say in your reply what the list covers and what it cannot (the paragraph in bold above).

An empty result does not prove the key was unused: accounts, regions or days may be missing from the folder.
