#!/usr/bin/env python3
"""Fluent Bit 로그에서 재시도를 포기한 묶음의 거절된 로그를 셉니다. 사용법: rejected_logs.py LOG_FOLDER

stdout: 인덱스, 오류 종류, 필드, 건수 (탭으로 구분)
읽지 못한 것이나 알 수 없는 것이 하나라도 있으면 목록을 출력하지 않고 exit code 1로 끝납니다.
"""
import gzip
import json
import os
import re
import stat
import sys
from collections import Counter

# kubectl logs의 --prefix, --timestamps가 붙인 앞부분은 건너뜁니다.
PREFIX = r"(?:\[pod/[^\]]+\] )?(?:\d{4}-\d\d-\d\dT[\d:.]+(?:Z|[+-]\d\d:\d\d) )?"
STAMP = r"\[\d{4}/\d\d/\d\d \d\d:\d\d:\d\d(?:\.\d+)?\] \[ *\w+\] "
LINE = re.compile("^" + PREFIX + STAMP + "(.*)$")
GLUED = re.compile(STAMP)
PLUGIN = re.compile(r"^\[output:(?:opensearch|es):([^\]]+)\] (.*)$")
PART = re.compile(r"^error: Output part (\d+)/(\d+): (.*)$")
ENGINE = re.compile(
    r"^\[engine\] (?:"
    r"(?P<retry>failed to flush chunk|throttled flush for chunk) '(?P<c1>[^']+)'.*? output=(?P<o1>[^\s]+)|"
    r"(?P<lost>chunk) '(?P<c2>[^']+)' (?:cannot be retried|is not retried \(no retry config\)): .*? output=(?P<o2>[^\s]+)|"
    r"(?P<unsched>retry for chunk) '(?P<c3>[^']+)' could not be scheduled: .*? output=(?P<o3>[^\s]+)|"
    r"(?P<saved>flush chunk) '(?P<c4>[^']+)' succeeded at retry .*? output=(?P<o4>[^\s]+))")
BODY = re.compile(r'\{"(?:took|errors|ingest_took)":')
FIELDS = [
    re.compile(r"failed to parse field \[(.+?)\] of type"),
    re.compile(r"object mapping for \[(.+?)\] tried to parse"),
    re.compile(r"failed to parse \[(.+?)\]"),
    re.compile(r"mapper \[(.+?)\] (?:cannot be changed|of different type)"),
]
STRICT = re.compile(r"dynamic introduction of \[(.+?)\] within \[(.+?)\] is not allowed")
VERSION = re.compile(r"Fluent Bit v(\d+)\.(\d+)\.(\d+)")
SILENT_ES = "Fluent Bit 3.1.7~5.1.1의 `es` 출력은 일부만 거절된 로그를 재시도도 기록도 없이 버립니다"
NO_REASON = ("응답이 없습니다. 출력 플러그인에 `Trace_Error On`이 꺼져 있거나, 로그가 중간부터이거나, "
             "OpenSearch에 연결하지 못한 시도입니다")


class Attempt:
    """한 번 보낸 결과. 응답을 다 읽지 못하면 why에 이유를 적습니다."""

    def __init__(self, why=NO_REASON, stored_nothing=False):
        # stored_nothing: 응답이 없어도, 뒤에 거절될 로그가 이 시도에서 저장되지 않은 것이 분명한 시도
        self.stored_nothing = stored_nothing
        self.why, self.items, self.parts, self.total, self.text = why, None, [], 0, None

    def read(self, text):
        try:
            body, end = json.JSONDecoder().raw_decode(text)
            body = json.loads(text[:end].encode("latin-1").decode("utf-8", "replace"))
            self.items = [next(iter(i.values())) for i in body["items"]]
            if not all(isinstance(i["status"], int) for i in self.items):
                raise ValueError
            return end
        except (ValueError, KeyError, TypeError, AttributeError, StopIteration):
            self.items = None
            self.why = "응답이 중간에 잘렸거나 깨졌습니다(`buffer_size`보다 큰 응답은 잘립니다)"
            return None


def accepted(item):
    return 200 <= item["status"] < 300 or item["status"] == 409


def field_of(reason):
    m = STRICT.search(reason)
    if m:
        return m[1] if m[2] == "_doc" else f"{m[2]}.{m[1]}"
    for pattern in FIELDS:
        m = pattern.search(reason)
        if m:
            return m[1]
    return "-"


def scan(path, text, problems, lost, waiting, maybe_es):
    """파일 하나를 읽어 포기한 묶음을 lost[(묶음, 출력)]에 담습니다."""
    pending = {}  # 출력 이름 -> 아직 어느 묶음인지 모르는 시도. None은 이름 없이 찍힌 응답
    history = {}  # (묶음, 출력) -> 시도 목록
    expect_body = None
    recognized = 0
    consumed = set()  # 응답(또는 실패 줄)을 연결한 적이 있는 출력. None은 이름 없이 찍힌 응답
    unsure = False

    def new(out, attempt):
        pending.setdefault(out, []).append(attempt)
        return attempt

    queue = text.split("\n")[::-1]
    number = 0
    while queue:
        line = queue.pop().rstrip("\r")
        number += 1
        match = LINE.match(line)
        if not match:
            start = BODY.search(line)
            if start:
                attempt = expect_body or new(None, Attempt())
                expect_body = None
                end = attempt.read(line[start.start():])
                if end is None:  # 잘린 응답 뒤에 다음 로그 줄이 붙어 있을 수 있습니다
                    glued = GLUED.search(line, start.start())
                    rest = line[glued.start():] if glued else ""
                else:
                    rest = line[start.start() + end:]
                if rest.strip():
                    queue.append(rest)
            elif "[engine] " in line or "[output:" in line:
                problems.append(f"{path} {number}번째 줄: 모르는 형식의 로그 줄입니다")
            continue
        recognized += 1
        expect_body = None
        message = match[1]
        plugin = PLUGIN.match(message)
        if plugin:
            out, said = plugin[1], plugin[2]
            part = PART.match(said)
            if part:
                attempts = pending.get(out) or [new(out, Attempt())]
                attempt = attempts[-1]
                if attempt.items is None:
                    attempt.why = "나뉘어 찍힌 응답(error: Output part)에 빠진 조각이 있습니다"
                if attempt.parts is not None and int(part[1]) == len(attempt.parts) + 1:
                    attempt.parts.append(part[3])
                    if int(part[1]) == int(part[2]):
                        attempt.read("".join(attempt.parts))
                else:
                    attempt.parts = None  # 뒤의 조각도 붙이지 않습니다
            elif said.rstrip() == "error: Output":
                expect_body = new(out, Attempt("응답이 중간에 잘렸습니다"))
            elif said.startswith("bulk response reported errors"):
                why = "첫 오류만 요약되어 있고 전체 응답이 없습니다. 출력 플러그인에 `Trace_Error On`이 필요합니다"
                if " unrecoverable record" in said:
                    problems.append(f"{path} {number}번째 줄: `drop_unrecoverable_records`가 버린 로그가 있습니다. 이 로그는 이 스크립트가 세지 못합니다")
                new(out, Attempt(why, stored_nothing=True))
            elif said.startswith(("http_do=", "HTTP status=")) and not said.startswith("HTTP Status="):
                new(out, Attempt(f"마지막 시도가 요청 전체의 실패입니다({said[:60]})",
                                 stored_nothing=said.startswith("HTTP status=4")))
            continue
        engine = ENGINE.match(message)
        if not engine:
            if message.startswith("[engine] ") and "chunk '" in message and "backlog chunk" not in message:
                problems.append(f"{path} {number}번째 줄: 모르는 engine 메시지입니다: {message[:100]}")
            continue
        n = next(i for i in "1234" if engine["c" + i])
        chunk, out = engine["c" + n], engine["o" + n]
        if engine["saved"]:  # 저장에 성공한 시도는 거절 응답이 없으므로 아무것도 가져가지 않습니다
            history.pop((chunk, out), None)
            continue
        own, nameless = pending.get(out, []), pending.get(None, [])
        found = own + nameless
        if found:
            consumed.add(out if own else None)
        if len(found) == 1:
            attempt = found[0]
            own.clear()
            nameless.clear()
        elif found:
            attempt = Attempt("여러 묶음의 응답이 섞여 찍혀서 어느 응답이 이 묶음의 것인지 알 수 없습니다")
            (own if own else nameless).pop(0)
            for other in own + nameless:
                other.items, other.why, other.parts = None, attempt.why, None
        else:
            attempt = Attempt()
            # 응답 줄에는 묶음 이름이 없습니다. 아무 말 없이 실패한 시도가 앞에서 남의 응답을 가져갔다면,
            # 응답을 빼앗긴 묶음이 여기처럼 빈손이 됩니다. 그러면 앞의 연결을 믿을 수 없습니다.
            if not unsure and (out in consumed or None in consumed):
                unsure = True
                problems.append(f"{path} {number}번째 줄: 묶음 {chunk} (output={out})의 시도에 연결할 응답이 없습니다. "
                                "그래서 앞의 응답이 어느 묶음의 것인지 믿을 수 없습니다(연결 실패처럼 응답 없이 실패한 시도가 "
                                "섞였거나, 출력 플러그인에 `Trace_Error On`이 꺼져 있습니다)")
        history.setdefault((chunk, out), []).append(attempt)
        if engine["lost"] or engine["unsched"]:
            key = (chunk, out)
            if key in lost:
                problems.append(f"{path}: 묶음 {chunk}의 포기 기록이 {lost[key][0]}에도 있습니다. 같은 로그를 두 번 받은 파일을 빼 주세요")
            else:
                lost[key] = (path, history.pop(key))
    waiting.update(history)
    # 3.1.7~5.1.1의 es는 묶음에서 한 건이라도 저장되면 나머지가 거절돼도 성공으로 보고, 아무것도 찍지 않습니다.
    # es를 쓴다는 줄은 시작할 때만 나오므로, 그 줄이 없다고 es가 아니라고 볼 수도 없습니다.
    version = VERSION.search(text)
    if not version or (3, 1, 7) <= tuple(map(int, version.groups())) < (5, 1, 2):
        if re.search(r"\[output:es:|output=es\.", text):
            problems.append(f"{path}: {SILENT_ES}. 이 로그에는 `es` 출력이 있어서 몇 건이 사라졌는지 알 수 없습니다")
        elif not re.search(r"\[output:opensearch:|output=opensearch\.", text) and not any(p == path for p, _ in lost.values()):
            problems.append(f"{path}: {SILENT_ES}. 어떤 출력을 쓰는지 이 로그에 나오지 않아서 0건이라고 할 수 없습니다")
        else:
            maybe_es.append(path)
    if not recognized:
        problems.append(f"{path}: Fluent Bit 로그 줄이 하나도 없습니다(빈 파일이거나 다른 형식)")
    elif text and not text.endswith("\n") and not text.endswith("}"):
        problems.append(f"{path}: 마지막 줄이 중간에 잘렸습니다")
    elif not text.startswith("Fluent Bit v") and "Fluent Bit v" not in text[:2000]:
        print(f"주의: {path}는 Fluent Bit이 시작한 때부터의 로그가 아닙니다. 그 전에 포기한 묶음은 알 수 없습니다", file=sys.stderr)


def files(root, problems):
    if os.path.isfile(root):
        yield root
        return

    def error(e):
        problems.append(f"{e.filename}: 폴더를 열 수 없습니다")

    for folder, dirs, names in os.walk(root, onerror=error):
        for d in dirs:
            if os.path.islink(os.path.join(folder, d)):
                problems.append(f"{os.path.join(folder, d)}: 링크로 연결된 폴더는 읽지 않았습니다")
        dirs.sort()
        for name in sorted(names):
            if name != ".DS_Store":
                yield os.path.join(folder, name)


def main():
    if len(sys.argv) != 2:
        sys.exit("사용법: rejected_logs.py LOG_FOLDER")
    problems, lost, waiting, maybe_es = [], {}, {}, []
    count = 0
    for path in files(sys.argv[1], problems):
        count += 1
        try:
            if not stat.S_ISREG(os.stat(path).st_mode):
                raise OSError("일반 파일이 아닙니다")
            with (gzip.open if path.endswith(".gz") else open)(path, "rb") as f:
                text = f.read().decode("latin-1")
        except (OSError, EOFError, ValueError, gzip.zlib.error) as e:
            problems.append(f"{path}: 읽을 수 없습니다({e})")
            continue
        scan(path, text, problems, lost, waiting, maybe_es)
    if not count:
        problems.append(f"{sys.argv[1]}: 읽을 파일이 없습니다")

    rows, examples = Counter(), {}
    # 409가 한 번이라도 온 출력은 `Generate_ID On`이라서, 이미 저장된 로그가 409로 돌아옵니다.
    has_ids = {out for (_, out), (_, attempts) in lost.items()
               for a in attempts for i in a.items or [] if i["status"] == 409}
    maybe_stored = 0
    for (chunk, out), (path, attempts) in lost.items():
        last = attempts[-1]
        where = f"{path}: 묶음 {chunk} (output={out})"
        if last.items is None:
            problems.append(f"{where}: {last.why}")
            continue
        earlier = [a.items for a in attempts[:-1] if a.items is not None]
        stored = set()
        if earlier:
            before = earlier[-1]
            if len(last.items) == len(before):  # 4.x는 묶음 전체를 같은 순서로 다시 보냅니다
                for items in earlier:
                    if len(items) == len(last.items):
                        stored.update(i for i, item in enumerate(items) if accepted(item))
            elif len(last.items) != sum(not accepted(i) for i in before):  # 5.x는 저장 안 된 것만 보냅니다
                problems.append(f"{where}: 마지막 응답의 건수가 앞선 시도와 맞지 않습니다. 다른 묶음의 응답일 수 있습니다")
                continue
        failed = [item for i, item in enumerate(last.items) if not accepted(item) and i not in stored]
        # 4.x는 새로 저장된 것(2xx)과 이미 저장된 것(409)이 섞인 응답도 실패로 봅니다. 이때는 버려진 로그가 없습니다.
        all_stored = {i["status"] == 409 for i in last.items} == {True, False}
        if not failed and all(accepted(i) for i in last.items) and not all_stored:
            problems.append(f"{where}: 포기한 묶음인데 마지막 응답에 실패한 로그가 없습니다. 다른 묶음의 응답일 수 있습니다")
        if out not in has_ids and any(a.items is None and not a.stored_nothing for a in attempts[:-1]):
            maybe_stored += sum(i["status"] == 429 or i["status"] >= 500 for i in failed)
        for item in failed:
            error = item.get("error") or {}
            reason = error.get("reason", "")
            key = (item.get("_index", "-"), error.get("type", "-"), field_of(reason))
            rows[key] += 1
            examples.setdefault((key[1], key[2]), reason)

    if problems:
        print("INCOMPLETE: 전체 목록을 만들 수 없습니다.", file=sys.stderr)
        for p in problems[:5]:
            print("- " + p, file=sys.stderr)
        if len(problems) > 5:
            print(f"- 그 밖에 {len(problems) - 5}건", file=sys.stderr)
        sys.exit(1)
    for key, n in sorted(rows.items()):
        print(*key, n, sep="\t")
    for (kind, field), reason in sorted(examples.items()):
        print(f"예: {kind} {field}: {reason[:160]}", file=sys.stderr)
    if maybe_stored:
        print(f"주의: 위 건수 중 {maybe_stored}건은 이미 저장됐을 수 있습니다. 429나 5xx로 거절됐는데, 앞에 응답 없이 끝난 "
              "시도가 있었습니다. OpenSearch에서 확인해 주세요", file=sys.stderr)
    if maybe_es:
        print(f"주의: {SILENT_ES}. 파일 {len(maybe_es)}개가 이 버전이거나 버전을 알 수 없습니다. Fluent Bit 설정에 `es` 출력도 있는지 "
              "확인해 주세요. 있으면 이 건수보다 더 사라졌을 수 있습니다", file=sys.stderr)
    print(f"파일 {count}개, 포기한 묶음 {len(lost)}개, 저장되지 않은 로그 {sum(rows.values())}건, "
          f"아직 재시도 중이라 뺀 묶음 {len(waiting)}개", file=sys.stderr)


main()
