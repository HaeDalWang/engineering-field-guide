---
name: cloudtrail-key-activity
description: 내려받은 CloudTrail 로그 폴더(.json.gz)에서 액세스 키 하나로 한 일을 전부 찾는다. Use when asked what an AWS access key (AKIA…, ASIA…) did, about a leaked key, or to search downloaded CloudTrail log files for one key.
---

# One access key in CloudTrail log files

Run the bundled script. It reads every `*.json.gz` under the folder, keeps the events signed with the key, drops duplicate deliveries and sorts by time.

    python3 <this skill's folder>/find_key.py LOG_FOLDER ACCESS_KEY > events.tsv

Columns: eventTime, eventSource, eventName, sourceIPAddress, eventID.

- Check the exit code. Not 0 means a file could not be read: say that the list is incomplete and name the file from the error. Never hand over a partial list as complete.
- Empty output with exit code 0 means that the key signed nothing in these logs.
- Temporary keys obtained with this key are different keys. Read them from `responseElements.credentials.accessKeyId` of its `AssumeRole`, `AssumeRoot`, `GetSessionToken` and `GetFederationToken` events and run the script for each.

If you must write your own search: match the field `userIdentity.accessKeyId`, not the key text, because other people's events about the key contain it too. Deduplicate on `eventID`. Use `set -o pipefail`. `rg` skips files that `.gitignore` lists unless you pass `-uu`. Digest files have no `Records`.
