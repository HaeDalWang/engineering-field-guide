"""CloudTrail 로그 폴더에서 액세스 키 하나가 한 일을 시간순으로 뽑는다. 사용법: find_key.py 폴더 키"""

import gzip
import json
import pathlib
import sys
from concurrent.futures import ProcessPoolExecutor

FIELDS = ("eventTime", "eventSource", "eventName", "sourceIPAddress", "eventID")


def find(path, key):
    with gzip.open(path) as f:
        records = json.load(f).get("Records", [])
    return ["\t".join(e.get(k) or "" for k in FIELDS) for e in records if e["userIdentity"].get("accessKeyId") == key]


if __name__ == "__main__":
    folder, key = sys.argv[1:]
    paths = list(pathlib.Path(folder).rglob("*.json.gz"))
    with ProcessPoolExecutor() as pool:
        lines = {line for found in pool.map(find, paths, [key] * len(paths), chunksize=32) for line in found}
    sys.stdout.writelines(line + "\n" for line in sorted(lines))
