---
name: cloudtrail-key-activity
description: 내려받은 CloudTrail 로그 폴더(.json.gz)에서 액세스 키 하나로 한 일을 전부 찾는다. Use when asked what an AWS access key (AKIA…, ASIA…) did, about a leaked key, or to search downloaded CloudTrail log files for one key.
---

# One access key in CloudTrail log files

Run the bundled script. It reads every `*.json.gz` and `*.json` under the folder, keeps the events signed with the key, drops duplicate deliveries and sorts by time.

    python3 <this skill's folder>/find_key.py LOG_FOLDER ACCESS_KEY > events.tsv

Columns: eventTime, eventSource, eventName, sourceIPAddress, eventID.

- Check the exit code. Not 0 means something in the folder was not read (broken or unreadable file, linked folder, other file type, or JSON that is not a delivered log file, such as saved `aws cloudtrail lookup-events` output): say that the list is incomplete and name it from the error (only `.git`, `.gitignore` and `.DS_Store` are passed over). If the file clearly is not a log, move it out and run again. Never hand over a partial list as complete.
- Empty output with exit code 0 means that no event in these logs carries this key ID. Do not turn that into "the key was not used": the folder may miss accounts, regions or days, and AWS documents that `accessKeyId` might not be present or might be an empty string.
- Temporary keys obtained with this key are different keys. Look at every `sts.amazonaws.com` event in the output (`AssumeRole`, `AssumeRoot`, `GetSessionToken`, `GetFederationToken` and any other call that returns credentials), read the new key from `responseElements.credentials.accessKeyId` in the log, and run the script for each new key. Do the same for `CreateAccessKey` events: the key made a new long-term key, and its ID is in the `responseElements` of that event (find it in the log by `eventID`).

If you must write your own search: match the field `userIdentity.accessKeyId`, not the key text, because other people's events about the key contain it too. Deduplicate on `eventID`. Use `set -o pipefail`. `rg` skips files that `.gitignore` lists unless you pass `-uu`. Digest files have no `Records`.
