---
name: fluent-bit-rejected-logs
description: Fluent Bit이 재시도 끝에 포기한 로그가 몇 건이고 OpenSearch/Elasticsearch가 왜 거절했는지 Fluent Bit 로그에서 센다. Use when logs are missing from OpenSearch or Elasticsearch, or for Fluent Bit "failed to flush chunk" / "chunk cannot be retried" and the reason for the rejection.
---

# Records that Fluent Bit gave up on

Run the bundled script on the folder of Fluent Bit logs (`kubectl logs` output). Do not read the logs or write your own parser first.

    python3 <this skill's folder>/rejected_logs.py LOG_FOLDER > rejected.tsv

Columns: index, error type, field (`-` if the error names none), count. It counts only chunks that were given up, only what was still not stored at the last attempt, and each record once. stderr shows one example reason per error.

- Exit code 0: if the user asked for this format, copy stdout as it is; do not recount it by hand. Lines on stderr that start with `주의:` are limits of the list: tell the user each one.
- Exit code not 0: the list cannot be complete, and nothing is printed on stdout. Say it is incomplete and why (the error names the file). Never build a list from the `first error:` summary or from the part that could be read. If the named file is clearly not a Fluent Bit log, move it out and run again.
- It reads the `opensearch` and `es` outputs in the default text log format.

## Limits to tell the user

- Response lines carry no chunk name, so the script pairs them by order. An attempt that failed without any response (for example a connection failure) can shift the pairing; the script exits 1 when a later attempt is left without one. It cannot see this if the log ends, or was cut, right there. So if the log shows connection errors and was trimmed or filtered, check the result against OpenSearch, or get the whole log.
- Without `Generate_ID On`, a record rejected with 429 or 5xx at the last attempt may already have been stored by an earlier attempt that got no response; the list then counts a stored record as lost.
- A log that does not begin at Fluent Bit's start cannot show chunks given up before it.

## When the reason is not in the logs

`Log_Level debug` does not print the reason on Fluent Bit 3.2.10 and 4.2.0. Turn on `Trace_Error` in the `[OUTPUT]` section that fails (`opensearch` or `es`), restart Fluent Bit, and wait until the error happens again:

    [OUTPUT]
        Name         opensearch
        Trace_Error  On

(`trace_error: on` in YAML. Keep the other settings.) Fluent Bit then prints the server's whole bulk response after `error: Output` (5.2: `error: Output part N/M:`), even at `info` level. Turn it `Off` again afterwards: the response is large and can contain field values from the logs.

- A response larger than `buffer_size` (default 512k) is cut: raise `buffer_size` while tracing.
- Do not use `Trace_Output On` for this: it prints every request body, that is the logs themselves, personal data included.
- Without `Generate_ID On`, 3.2 and 4.2 resend the whole chunk on every retry and store the good records again (duplicates).
