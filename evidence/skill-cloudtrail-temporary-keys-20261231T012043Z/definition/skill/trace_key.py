"""CloudTrail 로그 폴더에서 액세스 키와, 그 키로 발급받은 키가 한 일을 찾아 시간순으로 출력한다. 사용법: trace_key.py 폴더 키

읽지 않은 파일이나 폴더가 있거나, 새로 발급된 키를 알 수 없으면 찾은 것까지만 출력하고 에러(exit code 1)로 끝난다.
"""

import gzip
import json
import os
import re
import sys
from concurrent.futures import ProcessPoolExecutor
from concurrent.futures.process import BrokenProcessPool
from functools import partial

FIELDS = ("eventTime", "eventSource", "eventName", "sourceIPAddress", "eventID")
# 로그가 아닌 것이 분명해서, 읽지 않아도 알리지 않는 이름
NOT_LOGS = {".git", ".gitignore", ".DS_Store"}
# 성공하면 새 키가 생기는 API. 로그에 새 키 ID가 없으면 더 따라갈 수 없으므로 알린다.
ISSUES_KEY = {"AssumeRole", "AssumeRoleWithSAML", "AssumeRoleWithWebIdentity", "AssumeRoot",
              "GetSessionToken", "GetFederationToken", "CreateAccessKey"}


def signer(event):
    return (event.get("userIdentity") or {}).get("accessKeyId")


def new_keys(event):
    """이 요청의 응답에 담긴 새 키 ID. 임시 키는 credentials, CreateAccessKey는 accessKey에 있다."""
    response = event.get("responseElements") or {}
    found = (response.get(name) for name in ("credentials", "accessKey"))
    return [part["accessKeyId"] for part in found if isinstance(part, dict) and part.get("accessKeyId")]


def links(records):
    """(서명한 키, 새 키 또는 None, API 이름, eventID) 목록"""
    out = []
    for event in records:
        parent = signer(event)
        if not parent or event.get("errorCode"):
            continue
        name, children = event.get("eventName"), new_keys(event)
        if not children and name in ISSUES_KEY:
            children = [None]
        out += [(parent, child, name, event.get("eventID")) for child in children]
    return out


def signed_by(keys, records):
    """(중복을 거를 값, 출력할 줄) 목록"""
    out = []
    for event in records:
        if signer(event) in keys:
            line = "\t".join(str(event.get(field) or "") for field in FIELDS)
            out.append((event.get("eventID") or line, line))
    return out


def read(path, pick):
    """로그 파일 하나에서 pick이 고른 것과, 읽지 못했으면 그 이유를 돌려준다."""
    try:
        if not os.path.isfile(path):
            return [], f"{path}: 일반 파일이 아니거나 링크가 끊겼습니다"
        with (gzip.open if path.endswith(".gz") else open)(path, "rb") as f:
            log = json.load(f)
        if isinstance(log, dict) and isinstance(log.get("Records"), list):
            return pick(log["Records"]), None
        # 다이제스트 파일에는 이벤트가 없다.
        if isinstance(log, dict) and "digestStartTime" in log:
            return [], None
        return [], f"{path}: S3에 저장된 CloudTrail 로그 형식이 아닙니다 (Records 목록이 없음)"
    except Exception as error:  # 어떤 이유든 못 읽은 파일은 이름을 알려야 한다
        return [], f"{path}: {type(error).__name__}: {error}"


def read_all(paths, pick, unread):
    one = partial(read, pick=pick)
    try:
        with ProcessPoolExecutor() as pool:
            results = list(pool.map(one, paths, chunksize=32))
    except (OSError, BrokenProcessPool):  # 샌드박스 안에서는 프로세스 풀을 못 만들 수 있다. 그때는 하나씩 읽는다.
        results = [one(path) for path in paths]
    for found, error in results:
        if error:
            unread[error] = None
        yield from found


def log_files(folder, unread):
    paths = []
    # os.walk는 권한이 없어 못 여는 폴더를 onerror로 알려 준다.
    for base, folders, files in os.walk(folder, onerror=lambda error: unread.setdefault(str(error))):
        for name in folders:
            path = os.path.join(base, name)
            if os.path.islink(path):
                unread[f"{path}: 심볼릭 링크로 연결된 폴더라서 읽지 않았습니다"] = None
        for name in files:
            path = os.path.join(base, name)
            if name.endswith((".json.gz", ".json")):
                paths.append(path)
            elif not NOT_LOGS.intersection(os.path.relpath(path, folder).split(os.sep)):
                unread[f"{path}: .json.gz나 .json이 아니라서 읽지 않았습니다"] = None
    return sorted(paths)


def main():
    if len(sys.argv) != 3 or not re.fullmatch(r"(AKIA|ASIA)[A-Z0-9]{12,}", sys.argv[2]):
        sys.exit("사용법: trace_key.py 로그폴더 액세스키ID(AKIA… 또는 ASIA…)")
    folder, key = sys.argv[1:]
    unread = {}  # 순서를 지키면서 중복을 거른다
    paths = log_files(folder, unread)

    # 1단계: 어떤 키가 어떤 키를 발급받았는지 모은다. 2단계: 이어진 키가 서명한 이벤트를 모은다.
    edges = list(read_all(paths, links, unread))
    keys, chain, todo = {key}, [], [key]
    children = {}
    for parent, child, name, event_id in edges:
        children.setdefault(parent, []).append((child, name, event_id))
    lost = {}
    while todo:
        parent = todo.pop(0)
        for child, name, event_id in sorted(children.get(parent, []), key=str):
            if child is None:
                lost[f"{parent}의 {name} (eventID {event_id}): 새 키 ID가 로그에 없어서 더 따라가지 못했습니다"] = None
            elif child not in keys:
                keys.add(child)
                todo.append(child)
                chain.append(f"{child} ← {parent}의 {name}")

    events = dict(read_all(paths, partial(signed_by, keys), unread))
    sys.stdout.writelines(line + "\n" for line in sorted(events.values()))
    sys.stdout.flush()

    print(f"로그 파일 {len(paths)}개, 이벤트 {len(events)}건, 이어진 키 {len(chain)}개", *chain, sep="\n", file=sys.stderr)
    if not paths:
        unread[f"{folder}: 로그 파일(*.json.gz, *.json)이 하나도 없습니다"] = None
    if unread or lost:
        sys.exit("\n".join(["결과가 완전하지 않습니다. 읽지 못했거나 따라가지 못한 것:", *unread, *lost]))


if __name__ == "__main__":
    main()
