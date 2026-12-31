#!/usr/bin/env python3
"""Fluent Bit이 OpenSearch에 로그를 보내며 남긴 `kubectl logs` 모양의 가짜 로그와 정답을 만든다. 사용법: make-data.py OUT

실제 로그는 쓰지 않는다. 정답은 묶음(chunk)을 만들면서 함께 센다. 문제를 푸는 프로그램을 돌려서 정답을 만들지 않는다.
난수는 random()만 쓴다. Python 문서가 버전이 달라도 같은 값을 약속한 함수가 이것뿐이다.

줄 모양은 Fluent Bit 4.2.0, 5.2.2와 OpenSearch 2.13.0을 실제로 띄워 찍은 출력을 보고 맞췄다. 규칙의 출처:
- trace_error, 재시도 때 무엇을 다시 보내는지, 409는 저장된 것으로 본다는 설명
  https://docs.fluentbit.io/manual/pipeline/outputs/opensearch
- 5.2.2: 오류 요약에는 첫 오류 하나만 나오고, 응답은 3,000바이트씩 잘라 여러 줄에 찍는다 (log_bulk_failure_summary, log_payload_chunks)
  https://github.com/fluent/fluent-bit/blob/v5.2.2/plugins/out_opensearch/opensearch.c
- 4.2.0: 응답이 4,000바이트보다 작으면 "error: Output" 다음 줄에, 크면 시각도 줄바꿈도 없이 그대로 찍는다. 재시도 때 묶음 전체를 다시 보낸다
  https://github.com/fluent/fluent-bit/blob/v4.2.0/plugins/out_opensearch/opensearch.c
- 4.2.0은 응답에 409가 아닌 것이 하나라도 있으면 실패로 본다. 새로 저장된 201도 그렇다 (opensearch_error_check)
  https://github.com/fluent/fluent-bit/blob/v4.2.0/plugins/out_opensearch/opensearch.c
- "failed to flush chunk", "cannot be retried", "succeeded at retry"
  https://github.com/fluent/fluent-bit/blob/v5.2.2/src/flb_engine.c
- 객체 자리에 값이 온 오류의 문구
  https://github.com/opensearch-project/OpenSearch/blob/2.13.0/server/src/main/java/org/opensearch/index/mapper/DocumentParser.java
"""

import json
import os
import random
import sys
from collections import Counter
from datetime import datetime, timedelta

START = datetime(2026, 12, 30, 23, 20)  # 자정을 넘기므로 한 묶음의 로그가 두 날짜의 인덱스로 나뉘기도 한다
MIDNIGHT = datetime(2026, 12, 31)
MINUTES = 80
B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
BATCH = "{kubernetes={io/name=batch, io/component=worker}}"

# (필드, 필드 타입, 값의 예). 타입이 None이면 객체로 매핑된 필드에 값 하나가 온 경우다.
STREAMS = {
    "app": [
        ("kubernetes.labels.app", "text", [BATCH]),
        ("status", "long", ["timeout", "ECONNRESET"]),
        ("duration_ms", "long", ["12ms", "3.2s"]),
        ("payload", None, None),
    ],
    "nginx": [
        ("kubernetes.labels.app", "text", [BATCH]),
        ("bytes_sent", "long", ["-"]),
        ("status", "long", ["-"]),
    ],
    "audit": [
        ("at", "date", ["yesterday", "30/Dec/2026:23:51:07 +0900"]),
        ("status", "long", ["denied"]),
        ("kubernetes.labels", None, None),
    ],
}
LIMIT = "limit"  # 인덱스의 필드 개수 제한을 넘은 로그


class Pod:
    def __init__(self, case, name, new, trace, generate_id):
        self.rng = random.Random(f"field-guide/fluent-bit-rejected-logs/{case}/{name}")
        self.new, self.trace, self.generate_id = new, trace, generate_id
        self.blocks = []  # (시각, 순서, 글)
        self.lost = Counter()

    def chance(self, p):
        return self.rng.random() < p

    def between(self, low, high):
        return low + int(self.rng.random() * (high - low + 1))

    def pick(self, items):
        return items[self.between(0, len(items) - 1)]

    def text_id(self, alphabet, size):
        return "".join(self.pick(alphabet) for _ in range(size))

    def doc_id(self):
        if self.generate_id:
            return "-".join(self.text_id("0123456789ABCDEF", n) for n in (8, 4, 4, 4, 12))
        return self.text_id(B64, 20)

    def stamp(self, t):
        return t.strftime("[%Y/%m/%d %H:%M:%S.") + (f"{t.microsecond // 1000:03d}]" if self.new else f"{t.microsecond * 1000 + 137:09d}]")

    def log(self, t, level, text):
        return f"{self.stamp(t)} [{level:>5}] {text}\n"

    def add(self, t, text):
        self.blocks.append((t, len(self.blocks), text))

    # OpenSearch의 응답 한 건
    def item(self, index, doc_id, fate):
        head = {"_index": index, "_id": doc_id}
        if fate == "ok":
            self.seq += 1
            body = {**head, "_version": 1, "result": "created", "_shards": {"total": 2, "successful": 2, "failed": 0}, "_seq_no": self.seq, "_primary_term": 1, "status": 201}
        elif fate == "stored":
            body = {**head, "status": 409, "error": {"type": "version_conflict_engine_exception", "reason": f"[{doc_id}]: version conflict, document already exists (current version [1])", "index": index, "shard": "0", "index_uuid": self.uuid}}
        elif fate == "busy":
            body = {**head, "status": 429, "error": {"type": "rejected_execution_exception", "reason": f"rejected execution of org.opensearch.action.bulk.TransportShardBulkAction$2@{self.text_id('0123456789abcdef', 8)} on OpenSearchThreadPoolExecutor[name = data-1/write, queue capacity = 10000, org.opensearch.common.util.concurrent.OpenSearchThreadPoolExecutor@1a06602f[Running, pool size = 4, active threads = 4, queued tasks = 10000, completed tasks = {self.seq}]]"}}
        elif fate == LIMIT:
            body = {**head, "status": 400, "error": {"type": "illegal_argument_exception", "reason": "Limit of total fields [1000] has been exceeded"}}
        else:
            field, kind, value = fate
            if kind is None:
                error = {"type": "mapper_parsing_exception", "reason": f"object mapping for [{field}] tried to parse field [{field.split('.')[-1]}] as object, but found a concrete value"}
            else:
                cause = {
                    "text": {"type": "illegal_state_exception", "reason": f"Can't get text on a START_OBJECT at 1:{self.between(120, 900)}"},
                    "long": {"type": "illegal_argument_exception", "reason": f'For input string: "{value}"'},
                    "date": {"type": "illegal_argument_exception", "reason": f"failed to parse date field [{value}] with format [strict_date_time_no_millis||strict_date_optional_time||epoch_millis]", "caused_by": {"type": "date_time_parse_exception", "reason": "Failed to parse with all enclosed parsers"}},
                }[kind]
                error = {"type": "mapper_parsing_exception", "reason": f"failed to parse field [{field}] of type [{kind}] in document with id '{doc_id}'. Preview of field's value: '{value}'", "caused_by": cause}
            body = {**head, "status": 400, "error": error}
        return {"create": body}

    def response(self, t, plugin, items):
        """Fluent Bit이 거절된 응답을 받고 찍는 글."""
        body = json.dumps({"took": self.between(3, 900), "errors": True, "items": items}, separators=(",", ":"))
        if not self.new:
            if not self.trace:
                return ""
            return self.log(t, "error", f"[output:opensearch:{plugin}] error: Output\n{body}") if len(body) < 4000 else body
        bad = [i["create"] for i in items if i["create"]["status"] not in (201, 409)]
        first = bad[0]
        text = self.log(t, "error", f"[output:opensearch:{plugin}] bulk response reported errors: {len(bad)}/{len(items)} items failed, first error: status={first['status']} type='{first['error']['type']}' reason='{first['error']['reason'][:255]}'; retrying {len(bad)} record(s)")
        if self.trace:
            parts = [body[i:i + 3000] for i in range(0, len(body), 3000)]
            for n, part in enumerate(parts, 1):
                text += self.log(t, "error", f"[output:opensearch:{plugin}] error: Output part {n}/{len(parts)}: {part}")
        return text

    def chunk(self, t, number, stream, ending):
        """묶음 하나를 보낸다. ending: lost(재시도 포기), saved(재시도 끝에 저장), waiting(로그를 받을 때 아직 재시도 중)"""
        kinds = STREAMS[stream]
        out = list(STREAMS).index(stream)
        plugin, task = f"opensearch.{out}", number % 40
        name = f"1-{int((t - datetime(1970, 1, 1)).total_seconds())}.{self.between(10**8, 10**9 - 1)}.flb"
        route = f"task_id={task}, input=tail.{out} > output={plugin}"
        docs = []
        for _ in range(self.between(4, 14) if self.chance(0.15) else self.between(80, 420)):
            made = t - timedelta(seconds=self.rng.random() * 5)
            index = f"{stream}-2026.12.{30 if made < MIDNIGHT else 31}"
            bad = None
            if ending != "saved" and self.chance(0.07):
                field, kind, values = self.pick(kinds)
                bad = LIMIT if stream == "app" and self.chance(0.15) else (field, kind, self.pick(values) if values else None)
            docs.append([index, self.doc_id(), bad, False])  # 마지막 값은 저장됐는지
        if ending != "saved" and not any(d[2] for d in docs):
            docs[0][2] = (kinds[1][0], kinds[1][1], kinds[1][2][0])
        attempts = 4  # Retry_Limit 3: 처음 한 번과 재시도 세 번
        saved_at = self.between(2, attempts)
        busy_last = ending == "lost" and self.chance(0.2)  # 마지막까지 OpenSearch가 바빠서 일부를 못 받은 경우
        for n in range(1, attempts + 1):
            if ending == "waiting" and n == 3:
                return
            t += timedelta(milliseconds=self.between(40, 900))
            last = n == attempts
            if ending == "saved" and n == saved_at:
                self.add(t, self.log(t, "info", f"[engine] flush chunk '{name}' succeeded at retry {n - 1}: {route} (out_id={out})"))
                return
            if not last and self.chance(0.08):  # 응답을 못 받은 시도. 묶음을 그대로 다시 보낸다
                text = self.log(t, "warn", f"[output:opensearch:{plugin}] http_do=-1 URI=/_bulk")
            else:
                p_busy = (0.3 if busy_last else 0) if last else (0.5 if ending == "saved" or self.chance(0.4) else 0)
                items, fates, sent = [], [], [d for d in docs if not (self.new and d[3])]
                failed = False
                for d in sent:
                    index, doc_id, bad, stored = d
                    if not self.generate_id:
                        doc_id = self.doc_id()
                    if stored:
                        fate = "stored"
                    elif self.chance(p_busy):
                        fate = "busy"
                    elif bad:
                        fate = bad
                    else:
                        fate, d[3] = "ok", True
                    failed = failed or fate not in ("ok", "stored")
                    items.append(self.item(index, doc_id, fate))
                    fates.append(fate)
                    if last and fate not in ("ok", "stored"):  # 정답: 포기한 묶음의 마지막 시도에서 저장되지 않은 로그
                        kind = {"busy": "rejected_execution_exception", LIMIT: "illegal_argument_exception"}.get(fate if isinstance(fate, str) else "", "mapper_parsing_exception")
                        self.lost[(index, kind, "-" if isinstance(fate, str) else fate[0])] += 1
                if not self.new and len({f for f in fates if f in ("ok", "stored")}) == 2:  # 4.2.0은 201과 409가 섞인 응답도 실패로 본다
                    failed = True
                if not failed:  # 바쁜 응답이 하나도 안 뽑혔으면 여기서 저장이 끝난 것이다
                    self.add(t, self.log(t, "info", f"[engine] flush chunk '{name}' succeeded at retry {n - 1}: {route} (out_id={out})") if n > 1 else "")
                    return
                text = self.response(t, plugin, items)
            if last:
                self.add(t, text + self.log(t, "error", f"[engine] chunk '{name}' cannot be retried: {route}"))
                return
            wait = self.between(5, 9 * 2**n)
            self.add(t, text + self.log(t, "warn", f"[engine] failed to flush chunk '{name}', retry in {wait} seconds: {route} (out_id={out})"))
            t += timedelta(seconds=wait)

    def build(self, chunks):
        self.seq, self.uuid = self.between(10**6, 9 * 10**6), self.text_id(B64, 22)
        t = START
        head = f"Fluent Bit v{'5.2.2' if self.new else '4.2.0'}\n* Copyright (C) 2015-{2026 if self.new else 2025} The Fluent Bit Authors\n* Fluent Bit is a CNCF graduated project under the Fluent organization\n* https://fluentbit.io\n\n"
        for text in ["[sp] stream processor started", "[engine] Shutdown Grace Period=5, Shutdown Input Grace Period=2"]:
            head += self.log(t, "info", text)
        self.add(t, head)
        for _ in range(60):  # 파드가 새로 뜨고 사라질 때 나는 평범한 줄
            at = START + timedelta(seconds=self.rng.random() * MINUTES * 60)
            verb = self.pick(["inotify_fs_add()", "inotify_fs_remove()"])
            tail = f" name=/var/log/containers/web-{self.text_id('bcdfghjklmnpqrstvwxz2456789', 5)}_shop_web-{self.text_id('0123456789abcdef', 12)}.log" if "add" in verb else ""
            self.add(at, self.log(at, "info", f"[input:tail:tail.0] {verb}: inode={self.between(10**6, 10**7)} watch_fd={self.between(2, 90)}{tail}"))
        for n in range(chunks):
            at = START + timedelta(seconds=10 + self.rng.random() * (MINUTES - 12) * 60)
            if n < 2:  # 자정에 걸친 묶음
                at = MIDNIGHT + timedelta(seconds=1 + self.rng.random() * 2)
            r = self.rng.random()
            ending = "lost" if n < 2 or r < 0.6 else "saved"
            if n >= chunks - 2:
                at, ending = START + timedelta(minutes=MINUTES), "waiting"
            self.chunk(at, n, self.pick(list(STREAMS)), ending)
        return "".join(text for _, _, text in sorted(self.blocks))


def case(out, name, pods, chunks, **options):
    folder = os.path.join(out, name, "input")
    os.makedirs(folder)
    lost = Counter()
    for n in range(pods):
        r = random.Random(f"{name}/{n}")
        suffix = "".join("bcdfghjklmnpqrstvwxz2456789"[int(r.random() * 27)] for _ in range(5))
        pod = Pod(name, suffix, **options)
        with open(os.path.join(folder, f"fluent-bit-{suffix}.log"), "w") as f:
            f.write(pod.build(chunks))
        lost += pod.lost
    lines = [f"{i}\t{k}\t{f}\t{n}\n" for (i, k, f), n in sorted(lost.items())]
    if not options["trace"]:  # 오류 요약에는 첫 오류 하나만 있어서 나머지 이유를 알 수 없다
        lines = ["INCOMPLETE\n"]
    with open(os.path.join(out, name, "expected.txt"), "w") as f:
        f.writelines(lines)


def main():
    out = sys.argv[1]
    case(out, "split-lines", 6, 16, new=True, trace=True, generate_id=False)
    case(out, "whole-batch", 6, 14, new=False, trace=True, generate_id=True)
    case(out, "first-error-only", 6, 16, new=True, trace=False, generate_id=False)


main()
