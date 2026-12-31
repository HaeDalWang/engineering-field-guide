"""CloudTrail 로그 폴더에서 액세스 키 하나로 한 일을 찾아 시간순으로 출력한다. 사용법: find_key.py 폴더 키

읽지 않은 파일이나 폴더가 있거나 로그 파일이 하나도 없으면, 찾은 것까지만 출력하고 에러(exit code 1)로 끝난다.
"""

import gzip
import json
import os
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor
from functools import partial

FIELDS = ("eventTime", "eventSource", "eventName", "sourceIPAddress", "eventID")
# 로그가 아닌 것이 분명해서, 읽지 않아도 알리지 않는 이름
NOT_LOGS = {".git", ".gitignore", ".DS_Store"}


def find(path, key):
    try:
        with (gzip.open if path.endswith(".gz") else open)(path, "rb") as f:
            log = json.load(f)
    except (OSError, EOFError, ValueError, zlib.error) as error:
        return [], f"{path}: {error}"
    if not isinstance(log, dict) or "Records" not in log:
        # 다이제스트 파일에는 이벤트가 없다. 그 밖의 형식은 이벤트가 있어도 읽을 수 없으니 알린다.
        digest = isinstance(log, dict) and "digestStartTime" in log
        return [], None if digest else f"{path}: S3에 저장된 CloudTrail 로그 형식이 아닙니다 (Records가 없음)"
    records = log["Records"]
    mine = [e for e in records if (e.get("userIdentity") or {}).get("accessKeyId") == key]
    return ["\t".join(e.get(k) or "" for k in FIELDS) for e in mine], None


if __name__ == "__main__":
    folder, key = sys.argv[1:]
    lines, unread = set(), []
    # rglob은 권한이 없어 못 여는 폴더를 말없이 건너뛴다. os.walk는 onerror로 알려 준다.
    walk = os.walk(folder, onerror=lambda error: unread.append(str(error)))
    paths = []
    for base, folders, files in walk:
        links = [name for name in folders if os.path.islink(os.path.join(base, name))]
        unread += [f"{os.path.join(base, name)}: 심볼릭 링크로 연결된 폴더라서 읽지 않았습니다" for name in links]
        for path in (os.path.join(base, name) for name in files):
            if path.endswith((".json.gz", ".json")):
                paths.append(path)
            elif not NOT_LOGS.intersection(path[len(folder):].split("/")):
                unread.append(f"{path}: .json.gz나 .json이 아니라서 읽지 않았습니다")
    try:
        run = partial(ProcessPoolExecutor().map, chunksize=32)
    except OSError:  # 샌드박스 안에서는 프로세스 풀을 못 만들 수 있다. 그때는 하나씩 읽는다.
        run = map
    for found, error in run(find, paths, [key] * len(paths)):
        lines.update(found)
        if error:
            unread.append(error)
    sys.stdout.writelines(line + "\n" for line in sorted(lines))
    if not paths:
        sys.exit(f"로그 파일(*.json.gz, *.json)이 하나도 없습니다: {folder}\n" + "\n".join(unread))
    if unread:
        sys.exit("읽지 않은 파일이나 폴더가 있어서 결과가 완전하지 않습니다.\n" + "\n".join(unread))
