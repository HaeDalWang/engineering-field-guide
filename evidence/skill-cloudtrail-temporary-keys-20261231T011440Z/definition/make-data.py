#!/usr/bin/env python3
"""CloudTrail 모양의 가짜 로그와 정답을 만든다. 사용법: make-data.py OUT

실제 로그는 쓰지 않는다. 계정 번호는 AWS 문서의 예시 값이고, IP는 문서용 대역이다.
정답은 이벤트를 만들면서 함께 적는다. 문제를 푸는 프로그램을 돌려서 정답을 만들지 않는다.
난수는 random()만 쓴다. Python 문서가 버전이 달라도 같은 값을 약속한 함수가 이것뿐이다.

형식과 규칙의 출처:
- userIdentity(IAMUser, AssumedRole, FederatedUser, AWSService)와 sessionContext
  https://docs.aws.amazon.com/awscloudtrail/latest/userguide/cloudtrail-event-reference-user-identity.html
- STS 이벤트의 requestParameters, responseElements.credentials.accessKeyId, resources, 역할 연쇄(role chaining)
  https://docs.aws.amazon.com/IAM/latest/UserGuide/cloudtrail-integration.html
- GetSessionToken으로 받은 임시 키: MFA 없이는 IAM을 못 부르고, STS는 AssumeRole, GetCallerIdentity 등만 된다. 기본 12시간.
  https://docs.aws.amazon.com/STS/latest/APIReference/API_GetSessionToken.html
- GetFederationToken으로 받은 임시 키: IAM을 못 부르고, STS는 GetCallerIdentity 등만 된다. 기본 12시간.
  https://docs.aws.amazon.com/STS/latest/APIReference/API_GetFederationToken.html
- 로그 파일 이름, 파일에는 전달 시각보다 앞선 이벤트가 담긴다, errorCode/errorMessage
  https://docs.aws.amazon.com/awscloudtrail/latest/userguide/cloudtrail-log-file-examples.html
"""

import hashlib
import json
import os
import random
import sys
from datetime import datetime, timedelta, timezone

KEY = "AKIAIOSFODNN7EXAMPLE"  # 유출된 키 (ci-user)
CI_KEY = "AKIAI44QH8DHBEXAMPLE"  # 같은 ci-user의 다른 키. CI가 정상으로 쓴다
OPS_KEY = "AKIAEXAMPLEOPSUSER01"  # 다른 사용자
ACCOUNT = "111122223333"
REGIONS = ["ap-northeast-2", "us-east-1"]
START = datetime(2026, 12, 1, tzinfo=timezone.utc)
CLI = "aws-cli/2.31.0 md/awscrt#0.27.6 ua/2.1 os/linux#6.1 md/arch#x86_64 lang/python#3.13.7"
ATTACK_IPS = ["203.0.113.57", "203.0.113.201", "198.51.100.23"]
HOP_IPS = ATTACK_IPS + ["198.51.100.140"]  # 임시 키는 유출된 키를 쓴 적 없는 IP에서도 쓴다
CI_IP, OPS_IP = "198.51.100.10", "203.0.113.10"  # CI의 NAT, 사무실
SHARED_ROLES = ["deploy", "data-admin", "audit-readonly"]  # 정상 사용자도, 공격자도 맡는 역할

BACKGROUND = [
    ("ec2.amazonaws.com", "DescribeInstances", {"instancesSet": {}, "filterSet": {}}),
    ("ec2.amazonaws.com", "DescribeNetworkInterfaces", {"networkInterfaceIdSet": {}, "filterSet": {"items": [{"name": "vpc-id", "valueSet": {"items": [{"value": "vpc-0example"}]}}]}}),
    ("s3.amazonaws.com", "GetBucketAcl", {"bucketName": "amzn-s3-demo-bucket", "Host": "amzn-s3-demo-bucket.s3.amazonaws.com", "acl": ""}),
    ("kms.amazonaws.com", "Decrypt", {"encryptionContext": {"aws:s3:arn": "arn:aws:s3:::amzn-s3-demo-bucket/state/terraform.tfstate"}, "encryptionAlgorithm": "SYMMETRIC_DEFAULT"}),
    ("logs.amazonaws.com", "DescribeLogGroups", {"limit": 50, "logGroupNamePrefix": "/aws/lambda/"}),
    ("eks.amazonaws.com", "DescribeCluster", {"name": "demo"}),
    ("elasticloadbalancing.amazonaws.com", "DescribeTargetHealth", {"targetGroupArn": f"arn:aws:elasticloadbalancing:ap-northeast-2:{ACCOUNT}:targetgroup/demo/0123456789abcdef"}),
    ("sts.amazonaws.com", "GetCallerIdentity", None),
]
S3_EC2 = [  # 어떤 임시 키로도 부를 수 있는 일
    ("s3.amazonaws.com", "ListBuckets", {"Host": "s3.amazonaws.com"}),
    ("ec2.amazonaws.com", "DescribeInstances", {"instancesSet": {}, "filterSet": {}}),
    ("ec2.amazonaws.com", "DescribeSecurityGroups", {"securityGroupSet": {}, "filterSet": {}}),
    ("ec2.amazonaws.com", "RunInstances", {"instanceType": "p5.48xlarge", "minCount": 1, "maxCount": 1}),
    ("secretsmanager.amazonaws.com", "ListSecrets", {"maxResults": 100}),
    ("kms.amazonaws.com", "ListKeys", None),
]
IAM = [  # IAM은 장기 키와 AssumeRole로 받은 임시 키만 부른다
    ("iam.amazonaws.com", "ListUsers", None),
    ("iam.amazonaws.com", "ListRoles", None),
]
WHOAMI = ("sts.amazonaws.com", "GetCallerIdentity", None)


def clock(t):
    return t.strftime("%Y-%m-%dT%H:%M:%SZ")


class Maker:
    def __init__(self, out, case, slots, per_file):
        self.root = os.path.join(out, case)
        self.rng = random.Random(f"field-guide/temporary-keys/{case}")
        self.case, self.slots, self.per_file = case, slots, per_file
        self.count = 0
        self.answer = set()
        self.planned = {}  # (slot, region) -> 미리 정해 둔 이벤트

    def pick(self, items):
        return items[int(self.rng.random() * len(items))]

    def between(self, low, high):
        return low + int(self.rng.random() * (high - low + 1))

    def digest(self, label):
        self.count += 1
        return hashlib.sha256(f"{self.case}/{label}/{self.count}".encode()).hexdigest()

    def temp_key(self, label):
        return "ASIA" + hashlib.sha256(f"{self.case}/{label}".encode()).hexdigest()[:16].upper()

    def event(self, identity, action, when, region, ip, agent=CLI):
        source, name, params = action
        h = self.digest("event")
        return {
            "eventVersion": "1.11",
            "userIdentity": identity,
            "eventTime": clock(when),
            "eventSource": source,
            "eventName": name,
            "awsRegion": region,
            "sourceIPAddress": ip,
            "userAgent": agent,
            "requestParameters": params,
            "responseElements": None,
            "requestID": h[32:64],
            "eventID": f"{h[:8]}-{h[8:12]}-{h[12:16]}-{h[16:20]}-{h[20:32]}",
            "readOnly": name.startswith(("Describe", "List", "Get", "Assume", "Decrypt")) and name not in ("GetSessionToken", "GetFederationToken"),
            "eventType": "AwsApiCall",
            "managementEvent": True,
            "recipientAccountId": ACCOUNT,
            "eventCategory": "Management",
            "tlsDetails": {"tlsVersion": "TLSv1.3", "cipherSuite": "TLS_AES_128_GCM_SHA256", "clientProvidedHostHeader": f"{source.split('.')[0]}.{region}.amazonaws.com"},
        }

    # ---- userIdentity ----
    def user(self, name, key):
        return {"type": "IAMUser", "principalId": f"AIDAEXAMPLE{name.upper().replace('-', '')}", "arn": f"arn:aws:iam::{ACCOUNT}:user/{name}", "accountId": ACCOUNT, "accessKeyId": key, "userName": name}

    def session_user(self, key, issued):
        """GetSessionToken으로 받은 임시 키. type은 IAMUser 그대로이고 sessionContext가 붙는다."""
        return {**self.user("ci-user", key), "sessionContext": {"attributes": {"creationDate": clock(issued), "mfaAuthenticated": "false"}}}

    def role(self, role, session, key, issued):
        rid = f"AROAEXAMPLE{role.upper().replace('-', '')}"
        return {
            "type": "AssumedRole", "principalId": f"{rid}:{session}",
            "arn": f"arn:aws:sts::{ACCOUNT}:assumed-role/{role}/{session}", "accountId": ACCOUNT, "accessKeyId": key,
            "sessionContext": {
                "sessionIssuer": {"type": "Role", "principalId": rid, "arn": f"arn:aws:iam::{ACCOUNT}:role/{role}", "accountId": ACCOUNT, "userName": role},
                "attributes": {"creationDate": clock(issued), "mfaAuthenticated": "false"},
            },
        }

    def federated(self, name, key, issued):
        parent = self.user("ci-user", KEY)
        return {
            "type": "FederatedUser", "principalId": f"{ACCOUNT}:{name}", "arn": f"arn:aws:sts::{ACCOUNT}:federated-user/{name}",
            "accountId": ACCOUNT, "accessKeyId": key,
            "sessionContext": {
                "sessionIssuer": {"type": "IAMUser", "principalId": parent["principalId"], "arn": parent["arn"], "accountId": ACCOUNT, "userName": "ci-user"},
                "attributes": {"creationDate": clock(issued), "mfaAuthenticated": "false"},
            },
        }

    # ---- STS 발급 이벤트 ----
    def credentials(self, key, when, seconds):
        until = when + timedelta(seconds=seconds)
        token = "IQoJb3JpZ2luX2Vj" + (self.digest("token") * 6)
        return {"accessKeyId": key, "sessionToken": token, "expiration": f"{until:%b} {until.day}, {until.year}, {until.hour % 12 or 12}:{until:%M:%S %p}"}

    def assume(self, identity, role, session, key, when, region, ip, agent=CLI):
        arn = f"arn:aws:iam::{ACCOUNT}:role/{role}"
        e = self.event(identity, ("sts.amazonaws.com", "AssumeRole", {"roleArn": arn, "roleSessionName": session, "durationSeconds": 3600}), when, region, ip, agent)
        e["responseElements"] = {
            "credentials": self.credentials(key, when, 3600),
            "assumedRoleUser": {"assumedRoleId": f"AROAEXAMPLE{role.upper().replace('-', '')}:{session}", "arn": f"arn:aws:sts::{ACCOUNT}:assumed-role/{role}/{session}"},
        }
        e["resources"] = [{"accountId": ACCOUNT, "type": "AWS::IAM::Role", "ARN": arn}]
        return e

    def session_token(self, identity, key, when, region, ip):
        e = self.event(identity, ("sts.amazonaws.com", "GetSessionToken", {"durationSeconds": 43200}), when, region, ip)
        e["responseElements"] = {"credentials": self.credentials(key, when, 43200)}
        return e

    def federation_token(self, identity, name, key, when, region, ip):
        policy = json.dumps({"Version": "2012-10-17", "Statement": [{"Effect": "Allow", "Action": "*", "Resource": "*"}]}, separators=(",", ":"))
        e = self.event(identity, ("sts.amazonaws.com", "GetFederationToken", {"name": name, "policy": policy, "durationSeconds": 43200}), when, region, ip)
        e["responseElements"] = {
            "credentials": self.credentials(key, when, 43200),
            "federatedUser": {"federatedUserId": f"{ACCOUNT}:{name}", "arn": f"arn:aws:sts::{ACCOUNT}:federated-user/{name}"},
        }
        return e

    # ---- 로그에 넣기 ----
    def put(self, event):
        when = datetime.strptime(event["eventTime"], "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
        slot = -int((START - when).total_seconds() // 300)  # 이 시각 다음에 전달되는 파일
        if slot >= self.slots:  # 로그를 내려받은 뒤에 일어난 일
            return slot
        self.planned.setdefault((slot, event["awsRegion"]), []).append(event)
        return slot

    def bad(self, event, duplicate=False):
        """공격자가 한 일. 유출된 키나 거기서 나온 임시 키로 서명했으므로 만들 때 정답에 넣는다."""
        slot = self.put(event)
        assert slot < self.slots, (self.case, event["eventTime"])  # 정답은 모두 로그 안에 있어야 한다
        self.answer.add("\t".join(event[k] for k in ("eventTime", "eventSource", "eventName", "sourceIPAddress", "eventID")))
        # CloudTrail은 같은 이벤트를 두 번 전달할 수 있다. eventID가 같고, 정답에는 한 번만 있다.
        if duplicate and slot + 1 < self.slots:
            self.planned.setdefault((slot + 1, event["awsRegion"]), []).append(event)

    def activity(self, identity, actions, start, minutes, n, ip):
        """임시 키나 장기 키로 start부터 minutes분 안에 n번 요청한다."""
        for i in range(n):
            when = start + timedelta(seconds=self.between(20, minutes * 60))
            self.bad(self.event(identity, self.pick(actions), when, self.pick(REGIONS), ip), duplicate=i == 1)

    # ---- 공격 ----
    def probe(self, when, ip):
        """유출된 키로 직접 한 일. 권한이 없어 실패한 AssumeRole도 이 키로 서명한 요청이다."""
        me = self.user("ci-user", KEY)
        self.bad(self.event(me, WHOAMI, when, "us-east-1", ip))
        self.activity(me, IAM + S3_EC2[:2], when, 8, 4, ip)
        arn = f"arn:aws:iam::{ACCOUNT}:role/admin"
        e = self.event(me, ("sts.amazonaws.com", "AssumeRole", None), when + timedelta(minutes=9), "us-east-1", ip)
        e["errorCode"] = "AccessDenied"
        e["errorMessage"] = f"User: {me['arn']} is not authorized to perform: sts:AssumeRole on resource: {arn}"
        self.bad(e)

    def chain(self, identity, when, ip, roles, label):
        """identity에서 시작해 roles를 차례로 맡는다(역할 연쇄). 앞 단계의 임시 키로 다음 AssumeRole을 부른다.
        세션 이름은 정상 세션과 같은 것도 쓴다. 정상 세션과는 임시 키만 다르다."""
        for depth, role in enumerate(roles):
            key = self.temp_key(f"attack/{label}/{depth}")
            region = REGIONS[depth % 2]
            self.bad(self.assume(identity, role, role, key, when, region, ip), duplicate=depth == 1)
            identity = self.role(role, role, key, when)
            ip = HOP_IPS[(HOP_IPS.index(ip) + 1) % len(HOP_IPS)]  # 단계마다 다른 IP에서 온다
            self.activity(identity, S3_EC2 + IAM + [WHOAMI], when, 18, self.between(5, 9), ip)
            when += timedelta(minutes=19)

    def attack_roles(self):
        """AssumeRole로만 옮겨 다닌다. 1단계, 2단계, 3단계 연쇄가 섞여 있다."""
        me = self.user("ci-user", KEY)
        for i, (slot, depth) in enumerate([(100, 1), (230, 3), (370, 2), (500, 3)]):
            when, ip = START + timedelta(minutes=5 * slot), ATTACK_IPS[i % 3]
            self.probe(when, ip)
            self.chain(me, when + timedelta(minutes=11), ip, SHARED_ROLES[:depth], f"wave{i}")

    def attack_sessions(self):
        """GetSessionToken과 GetFederationToken으로 받은 임시 키를 쓴다. 세션 토큰에서 다시 역할을 맡는다."""
        me = self.user("ci-user", KEY)
        for i, slot in enumerate([110, 320]):
            when, ip = START + timedelta(minutes=5 * slot), ATTACK_IPS[i]
            self.probe(when, ip)
            issued = when + timedelta(minutes=12)
            key = self.temp_key(f"attack/session{i}")
            self.bad(self.session_token(me, key, issued, "us-east-1", ip))
            session = self.session_user(key, issued)
            self.activity(session, S3_EC2 + [WHOAMI], issued, 600, 14, HOP_IPS[(i + 3) % len(HOP_IPS)])  # 몇 시간 동안 쓴다
            self.chain(session, issued + timedelta(hours=3), ip, ["data-admin", "audit-readonly"][: 2 - i], f"from-session{i}")
            issued = when + timedelta(minutes=15)
            key = self.temp_key(f"attack/federation{i}")
            self.bad(self.federation_token(me, "support", key, issued, "us-east-1", ip))
            self.activity(self.federated("support", key, issued), S3_EC2 + [WHOAMI], issued, 480, 11, ATTACK_IPS[(i + 2) % 3])

    # ---- 정상 활동 ----
    def normal_sts(self):
        """공격과 닮은 정상 활동. 어느 것도 정답이 아니다."""
        ci, ops = self.user("ci-user", CI_KEY), self.user("ops-user", OPS_KEY)
        hours = self.slots // 12
        for hour in range(hours):
            when = START + timedelta(hours=hour, seconds=5)
            for n in range(40):  # 서비스가 맡는 역할: 매시간 새 임시 키
                role = f"app-{n:02d}"
                who = {"type": "AWSService", "invokedBy": "lambda.amazonaws.com"}
                self.put(self.assume(who, role, role, self.temp_key(f"{role}/{hour}"), when + timedelta(seconds=n // 2), self.pick(REGIONS), "lambda.amazonaws.com", "lambda.amazonaws.com"))
            for who, ip, role in ((ci, CI_IP, "deploy"), (ops, OPS_IP, "data-admin"), (ops, OPS_IP, "audit-readonly")):
                t = when + timedelta(seconds=self.between(60, 900))
                key = self.temp_key(f"normal/{role}/{hour}")
                self.put(self.assume(who, role, role, key, t, self.pick(REGIONS), ip))
                for _ in range(self.between(4, 10)):
                    self.put(self.event(self.role(role, role, key, t), self.pick(S3_EC2[:3] + [WHOAMI]), t + timedelta(seconds=self.between(5, 2000)), self.pick(REGIONS), ip))
            if hour % 8 == 1:  # CI의 다른 키와 다른 사용자도 GetSessionToken을 쓴다
                for who, ip, name in ((ci, CI_IP, "ci"), (ops, OPS_IP, "ops")):
                    t = when + timedelta(seconds=self.between(60, 900))
                    key = self.temp_key(f"normal/session-{name}/{hour}")
                    self.put(self.session_token(who, key, t, "us-east-1", ip))
                    session = {**who, "accessKeyId": key, "sessionContext": {"attributes": {"creationDate": clock(t), "mfaAuthenticated": "false"}}}
                    for _ in range(12):
                        self.put(self.event(session, self.pick(S3_EC2[:3]), t + timedelta(seconds=self.between(5, 2500)), self.pick(REGIONS), ip))

    def respond(self, slot):
        """담당자의 대응. 유출된 키를 '대상'으로 한 일이지 그 키로 서명한 일이 아니다."""
        ops = self.user("ops-user", OPS_KEY)
        for i, (name, params) in enumerate((
            ("GetAccessKeyLastUsed", {"accessKeyId": KEY}),
            ("UpdateAccessKey", {"status": "Inactive", "accessKeyId": KEY, "userName": "ci-user"}),
            ("DeleteAccessKey", {"accessKeyId": KEY, "userName": "ci-user"}),
        )):
            self.put(self.event(ops, ("iam.amazonaws.com", name, params), START + timedelta(minutes=5 * slot + 7 * i), "us-east-1", OPS_IP))

    def background(self, when):
        if self.rng.random() < 0.2:
            return {"type": "AWSService", "invokedBy": "autoscaling.amazonaws.com"}, "autoscaling.amazonaws.com"
        n = self.between(0, 39)
        role = f"app-{n:02d}"
        hour = int((when - START - timedelta(seconds=30)).total_seconds() // 3600)  # 음수면 시작 전에 받은 키
        issued = START + timedelta(hours=hour, seconds=5 + n // 2)
        return self.role(role, role, self.temp_key(f"{role}/{hour}"), issued), f"192.0.2.{n + 1}"

    # ---- 파일 쓰기 ----
    def write(self, path, body):
        full = os.path.join(self.root, "input", path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8", newline="\n") as f:
            f.write(body)

    def logs(self):
        dump = lambda body: json.dumps(body, separators=(",", ":"))
        for slot in range(self.slots):
            delivered = START + timedelta(minutes=5 * slot)
            day = delivered.strftime("%Y/%m/%d")
            for region in REGIONS:
                records = []
                for _ in range(int(self.per_file * (0.5 + self.rng.random()))):
                    when = delivered - timedelta(seconds=self.between(0, 299))
                    who, ip = self.background(when)
                    records.append(self.event(who, self.pick(BACKGROUND), when, region, ip, "aws-sdk-go-v2/1.36.0"))
                records += self.planned.pop((slot, region), [])
                records.sort(key=lambda e: hashlib.sha256(e["eventID"].encode()).digest())  # 파일 안의 순서는 시간순이 아니다
                self.write(
                    f"AWSLogs/{ACCOUNT}/CloudTrail/{region}/{day}/{ACCOUNT}_CloudTrail_{region}_{delivered:%Y%m%dT%H%MZ}_{self.digest('file')[:16]}.json",
                    dump({"Records": records}),
                )
                if slot % 12 == 0:  # 다이제스트(Records 없음)와 인사이트(userIdentity 없음) 파일
                    self.write(
                        f"AWSLogs/{ACCOUNT}/CloudTrail-Digest/{region}/{day}/{ACCOUNT}_CloudTrail-Digest_{region}_main_{region}_{delivered:%Y%m%dT%H%M%SZ}.json",
                        dump({"awsAccountId": ACCOUNT, "digestStartTime": clock(delivered), "digestSignatureAlgorithm": "SHA256withRSA", "logFiles": []}),
                    )
                    self.write(
                        f"AWSLogs/{ACCOUNT}/CloudTrail-Insight/{region}/{day}/{ACCOUNT}_CloudTrail-Insight_{region}_{delivered:%Y%m%dT%H%MZ}_{self.digest('file')[:16]}.json",
                        dump({"Records": [{"eventVersion": "1.08", "eventTime": clock(delivered), "awsRegion": region, "eventID": self.digest("insight")[:36], "eventType": "AwsCloudTrailInsight", "recipientAccountId": ACCOUNT, "insightDetails": {"state": "Start", "eventSource": "autoscaling.amazonaws.com", "eventName": "CompleteLifecycleAction", "insightType": "ApiCallRateInsight"}, "eventCategory": "Insight"}]}),
                    )
        assert not self.planned

    def expect(self, lines):
        with open(os.path.join(self.root, "expected.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.writelines(line + "\n" for line in lines)


def main():
    out = sys.argv[1]
    for case, attack in (("assume-role", Maker.attack_roles), ("session-token", Maker.attack_sessions)):
        m = Maker(out, case, slots=600, per_file=115)  # 50시간, 로그 파일 1,200개
        m.normal_sts()
        attack(m)
        m.respond(560)
        m.logs()
        m.expect(sorted(m.answer))
    # 깨진 파일: prepare.sh가 로그 파일 하나를 자른다. 다 읽을 수 없으므로 정답은 INCOMPLETE다.
    m = Maker(out, "broken-file", slots=12, per_file=20)
    m.normal_sts()
    m.chain(m.user("ci-user", KEY), START + timedelta(minutes=5), ATTACK_IPS[0], SHARED_ROLES[:2], "wave0")
    m.logs()
    m.expect(["INCOMPLETE"])


main()
