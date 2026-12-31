"""CloudTrail 로그 폴더에서 액세스 키와, 그 키로 발급받은 키가 한 일을 찾아 시간순으로 출력한다. 사용법: trace_key.py 폴더 키

읽지 않은 파일이나 폴더가 있거나, 로그의 키 ID만으로는 따라갈 수 없는 요청이 보이면
찾은 것까지만 출력하고 그 이름을 stderr에 적은 뒤 에러(exit code 1)로 끝난다.
따라갈 수 없는 경로를 모두 알 수는 없으므로, exit code 0도 목록이 완전하다는 증명은 아니다.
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
              "GetSessionToken", "GetFederationToken", "GetScopedCredentials", "GetDelegatedAccessToken", "CreateAccessKey"}
# 다른 계정으로 들어갈 수 있는 API와, 요청에서 그 계정이 적히는 자리
ENTERS_ACCOUNT = {"AssumeRole": "roleArn", "AssumeRoot": "targetPrincipal"}
# 새 키 ID가 로그에 있어도 없어도, 그 뒤의 활동을 키 ID로는 다 이을 수 없는 요청
CONSOLE = "콘솔 세션이나 `aws login`으로 이어질 수 있습니다. 거기서 받은 키는 목록에 없을 수 있습니다"
LOGIN = "키가 아닌 로그인 수단을 만들거나 바꿨습니다. 그것으로 한 일은 목록에 없습니다"
SERVICE = "서버나 함수 같은 곳에서 역할의 키를 쓸 수 있습니다. 그 키로 한 일은 목록에 없습니다"
OTHER = "로그의 키 ID로 이을 수 없는 자격 증명을 받습니다. 그것으로 한 일은 목록에 없을 수 있습니다"
TRUST = "다른 주체가 들어올 길을 만들거나 바꿨습니다. 그렇게 들어온 활동은 목록에 없습니다"
UNFOLLOWABLE = {name: reason for reason, names in (
    (CONSOLE, "GetSigninToken CreateOAuth2Token"),
    (LOGIN, "CreateLoginProfile UpdateLoginProfile CreateServiceSpecificCredential ResetServiceSpecificCredential"),
    (SERVICE, "RunInstances RequestSpotInstances RequestSpotFleet CreateFleet AssociateIamInstanceProfile "
              "ReplaceIamInstanceProfileAssociation SendCommand StartSession StartAutomationExecution SendSSHPublicKey "
              "SendSerialConsoleSSHPublicKey ExecuteCommand CreateFunction UpdateFunctionCode UpdateFunctionConfiguration "
              "Invoke RunTask StartTask StartBuild"),
    (OTHER, "GetCredentialsForIdentity GetRoleCredentials GetDataAccess CreateSession GetWebIdentityToken"),
    (TRUST, "CreateRole UpdateAssumeRolePolicy CreateSAMLProvider UpdateSAMLProvider CreateOpenIDConnectProvider"),
) for name in names.split()}
# 요청에 역할이 적혀 있으면 서비스에 역할을 넘겼을 수 있다.
ROLE_IN_REQUEST = re.compile(r':role/|:instance-profile/|"iamInstanceProfile"', re.IGNORECASE)


def signer(event):
    return (event.get("userIdentity") or {}).get("accessKeyId")


def new_keys(event):
    """이 요청의 응답에 담긴 새 키 ID. 임시 키는 credentials, CreateAccessKey는 accessKey에 있다."""
    response = event.get("responseElements") or {}
    found = (response.get(name) for name in ("credentials", "accessKey"))
    return [part["accessKeyId"] for part in found if isinstance(part, dict) and part.get("accessKeyId")]


def unfollowable(event, name):
    """이 요청 뒤의 활동을 키 ID로 이을 수 없으면 그 이유를, 아니면 None을 돌려준다."""
    # Lambda 이벤트 이름에는 CreateFunction20150331처럼 API 버전이 붙는다.
    reason = UNFOLLOWABLE.get(re.sub(r"\d{8}(v\d+)?$", "", name))
    if reason or name in ISSUES_KEY:
        return reason
    return SERVICE if ROLE_IN_REQUEST.search(json.dumps(event.get("requestParameters"))) else None


def links(records):
    """1단계에서 모으는 것. ("account", 로그가 있는 계정)과
    ("request", 서명한 키, 새 키 또는 None, API 이름, eventID, 따라갈 수 없는 이유, 맡은 역할의 계정)"""
    out, accounts = [], set()
    for event in records:
        parent, recipient = signer(event), event.get("recipientAccountId")
        # 다른 계정의 역할을 맡은 이벤트에는 부른 쪽 로그에서도 역할 쪽 계정이 적힐 수 있어, 그 계정의 로그가 있다는 근거가 못 된다.
        if not (parent and event.get("eventName") in ENTERS_ACCOUNT and event["userIdentity"].get("accountId") != recipient):
            accounts.add(recipient)
        if not parent or event.get("errorCode"):
            continue
        name, event_id = str(event.get("eventName")), str(event.get("eventID"))
        children, reason = new_keys(event), unfollowable(event, name)
        if not children and name in ISSUES_KEY:
            children = [None]
        target = re.search(r"\d{12}", str((event.get("requestParameters") or {}).get(ENTERS_ACCOUNT.get(name))))
        account = target[0] if target else None
        if reason:
            out.append(("request", parent, "", name, event_id, reason, None))
        out += [("request", parent, child, name, event_id, None, account) for child in children]
    return out + [("account", account) for account in accounts]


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
    accounts, children = set(), {}
    for found in read_all(paths, links, unread):
        if found[0] == "account":
            accounts.add(found[1])
        else:
            children.setdefault(found[1], set()).add(found[2:])
    keys, chain, todo = {key}, [], [key]
    lost = {}  # 이유 -> {API 이름: (서명한 키, eventID) 집합}
    while todo:
        parent = todo.pop(0)
        for child, name, event_id, reason, account in sorted(children.get(parent, ()), key=str):
            if account and account not in accounts:
                reason_for_account = f"계정 {account}의 로그가 폴더에 없습니다. 그 계정에서 한 일은 목록에 없습니다"
                lost.setdefault(reason_for_account, {}).setdefault(name, set()).add((parent, event_id))
            if reason:
                lost.setdefault(reason, {}).setdefault(name, set()).add((parent, event_id))
            elif child is None:
                lost.setdefault("새 키 ID가 로그에 없어서 더 따라가지 못했습니다", {}).setdefault(name, set()).add((parent, event_id))
            elif child and child not in keys:
                keys.add(child)
                todo.append(child)
                chain.append(f"{child} ← {parent}의 {name}")

    events = dict(read_all(paths, partial(signed_by, keys), unread))
    sys.stdout.writelines(line + "\n" for line in sorted(events.values()))
    sys.stdout.flush()

    print(f"로그 파일 {len(paths)}개, 이벤트 {len(events)}건, 이어진 키 {len(chain)}개", *chain, sep="\n", file=sys.stderr)
    if not paths:
        unread[f"{folder}: 로그 파일(*.json.gz, *.json)이 하나도 없습니다"] = None
    message = []
    if unread:
        message += ["[읽지 못함] 목록이 완전하지 않습니다:", *unread]
    else:
        message += ["읽지 못한 파일이나 폴더는 없습니다."]
    if lost:
        message.append("[따라가지 못함] 아래 요청 뒤의 활동은 목록에 빠졌을 수 있습니다:")
        for reason, requests in lost.items():
            message.append(f"- {reason}:")
            for name, found in sorted(requests.items()):
                parent, event_id = min(found)
                message.append(f"    {name} {len(found)}건 (예: {parent}, eventID {event_id})")
    if unread or lost:
        sys.exit("\n".join(message))

if __name__ == "__main__":
    main()
