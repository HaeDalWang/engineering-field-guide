"""CloudTrail 로그 폴더에서 액세스 키 하나로 한 일을 찾아 시간순으로 출력한다. 사용법: find_key.py 폴더 키

읽지 못한 파일이나 폴더가 있거나 로그 파일이 하나도 없으면, 찾은 것까지만 출력하고 에러(exit code 1)로 끝난다.
"""

import gzip
import json
import os
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor
from functools import partial

FIELDS = ("eventTime", "eventSource", "eventName", "sourceIPAddress", "eventID")


def find(path, key):
    try:
        with (gzip.open if path.endswith(".gz") else open)(path, "rb") as f:
            log = json.load(f)
    except (OSError, EOFError, ValueError, zlib.error) as error:
        return [], f"{path}: {error}"
    records = log.get("Records", []) if isinstance(log, dict) else []
    mine = [e for e in records if (e.get("userIdentity") or {}).get("accessKeyId") == key]
    return ["\t".join(e.get(k) or "" for k in FIELDS) for e in mine], None


if __name__ == "__main__":
    folder, key = sys.argv[1:]
    lines, unread = set(), []
    # rglob은 권한이 없어 못 여는 폴더를 말없이 건너뛴다. os.walk는 onerror로 알려 준다.
    walk = os.walk(folder, onerror=lambda error: unread.append(str(error)))
    names = [os.path.join(base, name) for base, _, files in walk for name in files]
    paths = [name for name in names if name.endswith((".json.gz", ".json"))]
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
        sys.exit("읽지 못한 파일이나 폴더가 있어서 결과가 완전하지 않습니다.\n" + "\n".join(unread))
