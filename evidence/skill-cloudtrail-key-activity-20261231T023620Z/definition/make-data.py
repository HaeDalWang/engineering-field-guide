#!/usr/bin/env python3
"""CloudTrail 모양의 가짜 로그와 정답을 만든다. 사용법: make-data.py OUT

실제 로그는 쓰지 않는다. 계정 번호와 키는 AWS 문서의 예시 값이다.
정답은 이벤트를 만들면서 함께 적는다. 비교할 방법으로 정답을 만들지 않는다.
난수는 random()만 쓴다. Python 문서가 버전이 달라도 같은 값을 약속한 함수가 이것뿐이다.
"""

import hashlib
import json
import os
import random
import sys
from datetime import datetime, timedelta, timezone

KEY = "AKIAIOSFODNN7EXAMPLE"
ACCOUNT = "111122223333"
REGIONS = ["ap-northeast-2", "us-east-1"]
START = datetime(2026, 12, 1, tzinfo=timezone.utc)

BACKGROUND = [
    ("ec2.amazonaws.com", "DescribeInstances", {"instancesSet": {}, "filterSet": {}}),
    ("ec2.amazonaws.com", "DescribeNetworkInterfaces", {"networkInterfaceIdSet": {}, "filterSet": {"items": [{"name": "vpc-id", "valueSet": {"items": [{"value": "vpc-0example"}]}}]}}),
    ("s3.amazonaws.com", "GetBucketAcl", {"bucketName": "amzn-s3-demo-bucket", "Host": "amzn-s3-demo-bucket.s3.amazonaws.com", "acl": ""}),
    ("kms.amazonaws.com", "Decrypt", {"encryptionContext": {"aws:s3:arn": "arn:aws:s3:::amzn-s3-demo-bucket/state/terraform.tfstate"}, "encryptionAlgorithm": "SYMMETRIC_DEFAULT"}),
    ("sts.amazonaws.com", "AssumeRole", {"roleArn": f"arn:aws:iam::{ACCOUNT}:role/deploy", "roleSessionName": "deploy", "durationSeconds": 3600}),
    ("logs.amazonaws.com", "DescribeLogGroups", {"limit": 50, "logGroupNamePrefix": "/aws/lambda/"}),
    ("eks.amazonaws.com", "DescribeCluster", {"name": "demo"}),
    ("elasticloadbalancing.amazonaws.com", "DescribeTargetHealth", {"targetGroupArn": f"arn:aws:elasticloadbalancing:ap-northeast-2:{ACCOUNT}:targetgroup/demo/0123456789abcdef"}),
]
BY_KEY = [
    ("sts.amazonaws.com", "GetCallerIdentity", None),
    ("iam.amazonaws.com", "ListUsers", None),
    ("s3.amazonaws.com", "ListBuckets", {"Host": "s3.amazonaws.com"}),
    ("ec2.amazonaws.com", "DescribeInstances", {"instancesSet": {}, "filterSet": {}}),
    ("ec2.amazonaws.com", "RunInstances", {"instanceType": "p5.48xlarge", "minCount": 1, "maxCount": 1}),
    ("iam.amazonaws.com", "CreateUser", {"userName": "support"}),
]
# 키가 한 일이 아니라, 다른 사람이 이 키를 두고 한 일. 글자만 찾으면 같이 걸린다.
ABOUT_KEY = [
    ("iam.amazonaws.com", "UpdateAccessKey", {"status": "Inactive", "accessKeyId": KEY, "userName": "ci-user"}),
    ("iam.amazonaws.com", "GetAccessKeyLastUsed", {"accessKeyId": KEY}),
    ("iam.amazonaws.com", "DeleteAccessKey", {"accessKeyId": KEY, "userName": "ci-user"}),
]


class Maker:
    def __init__(self, out, case):
        self.root = os.path.join(out, case)
        self.rng = random.Random(f"field-guide/{case}")
        self.case = case
        self.count = 0
        self.answer = set()

    def pick(self, items):
        return items[int(self.rng.random() * len(items))]

    def digest(self, label):
        self.count += 1
        return hashlib.sha256(f"{self.case}/{label}/{self.count}".encode()).hexdigest()

    def event(self, identity, action, when, region, ip):
        source, name, params = action
        h = self.digest("event")
        return {
            "eventVersion": "1.11",
            "userIdentity": identity,
            "eventTime": when.strftime("%Y-%m-%dT%H:%M:%SZ"),
            "eventSource": source,
            "eventName": name,
            "awsRegion": region,
            "sourceIPAddress": ip,
            "userAgent": "aws-cli/2.31.0 md/awscrt#0.27.6 ua/2.1 os/linux#6.1 md/arch#x86_64 lang/python#3.13.7",
            "requestParameters": params,
            "responseElements": None,
            "requestID": h[32:64],
            "eventID": f"{h[:8]}-{h[8:12]}-{h[12:16]}-{h[16:20]}-{h[20:32]}",
            "readOnly": name.startswith(("Describe", "List", "Get")),
            "eventType": "AwsApiCall",
            "managementEvent": True,
            "recipientAccountId": ACCOUNT,
            "eventCategory": "Management",
            "tlsDetails": {"tlsVersion": "TLSv1.3", "cipherSuite": "TLS_AES_128_GCM_SHA256", "clientProvidedHostHeader": f"{source.split('.')[0]}.{region}.amazonaws.com"},
        }

    def someone_else(self):
        if self.rng.random() < 0.2:
            return {"type": "AWSService", "invokedBy": "autoscaling.amazonaws.com"}, "autoscaling.amazonaws.com"
        n = int(self.rng.random() * 40)
        role = f"app-{n:02d}"
        temp_key = "ASIA" + hashlib.sha256(role.encode()).hexdigest()[:16].upper()
        return {
            "type": "AssumedRole",
            "principalId": f"AROAEXAMPLE{n:010d}:{role}",
            "arn": f"arn:aws:sts::{ACCOUNT}:assumed-role/{role}/{role}",
            "accountId": ACCOUNT,
            "accessKeyId": temp_key,
            "sessionContext": {
                "sessionIssuer": {"type": "Role", "principalId": f"AROAEXAMPLE{n:010d}", "arn": f"arn:aws:iam::{ACCOUNT}:role/{role}", "accountId": ACCOUNT, "userName": role},
                "attributes": {"creationDate": "2026-12-01T00:00:00Z", "mfaAuthenticated": "false"},
            },
        }, f"10.0.{n}.{int(self.rng.random() * 250) + 1}"

    def key_owner(self):
        return {"type": "IAMUser", "principalId": "AIDAEXAMPLEEXAMPLEEXA", "arn": f"arn:aws:iam::{ACCOUNT}:user/ci-user", "accountId": ACCOUNT, "accessKeyId": KEY, "userName": "ci-user"}

    def write(self, path, body):
        full = os.path.join(self.root, "input", path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8", newline="\n") as f:
            f.write(body)

    def logs(self, files, events, key_every, about_key):
        """key_every: 몇 번째 파일마다 키를 쓸지. 0이면 한 번도 안 쓴다."""
        carried = []
        for i in range(files):
            when = START + timedelta(minutes=5 * i)
            region = REGIONS[i % 2]
            records = []
            for _ in range(int(events * (0.5 + self.rng.random()))):
                who, ip = self.someone_else()
                records.append(self.event(who, self.pick(BACKGROUND), when, region, ip))
            if about_key and i % (files // 3) == 1:
                who, ip = self.someone_else()
                records.append(self.event(who, ABOUT_KEY[(i // (files // 3)) % 3], when, "us-east-1", ip))
            # CloudTrail은 같은 이벤트를 두 번 줄 수 있다. 그때 eventID가 같다(AWS 사용자 가이드).
            records += carried
            carried = []
            if key_every and i % key_every == key_every // 2:
                mine = [
                    self.event(self.key_owner(), self.pick(BY_KEY), when + timedelta(seconds=n), region, f"203.0.113.{int(self.rng.random() * 250) + 1}")
                    for n in range(1 if key_every == 1 else 5)
                ]
                for e in mine:
                    self.answer.add("\t".join(e[k] for k in ("eventTime", "eventSource", "eventName", "sourceIPAddress", "eventID")))
                carried = mine[:1]
                records += mine
            records.sort(key=lambda e: hashlib.sha256(e["eventID"].encode()).digest())  # 파일 안의 순서는 시간순이 아니다
            day = when.strftime("%Y/%m/%d")
            unique = self.digest("file")[:16]
            self.write(
                f"AWSLogs/{ACCOUNT}/CloudTrail/{region}/{day}/{ACCOUNT}_CloudTrail_{region}_{when:%Y%m%dT%H%MZ}_{unique}.json",
                json.dumps({"Records": records}, separators=(",", ":")),
            )
            if i % 12 == 0:  # 로그 검증을 켜면 Records가 없는 다이제스트 파일이 같은 버킷에 쌓인다
                self.write(
                    f"AWSLogs/{ACCOUNT}/CloudTrail-Digest/{region}/{day}/{ACCOUNT}_CloudTrail-Digest_{region}_main_{region}_{when:%Y%m%dT%H%M%SZ}.json",
                    json.dumps({"awsAccountId": ACCOUNT, "digestStartTime": f"{when:%Y-%m-%dT%H:%M:%SZ}", "digestSignatureAlgorithm": "SHA256withRSA", "logFiles": []}, separators=(",", ":")),
                )
                # 인사이트를 켜면 userIdentity가 없는 이벤트도 쌓인다
                self.write(
                    f"AWSLogs/{ACCOUNT}/CloudTrail-Insight/{region}/{day}/{ACCOUNT}_CloudTrail-Insight_{region}_{when:%Y%m%dT%H%MZ}_{self.digest('file')[:16]}.json",
                    json.dumps({"Records": [{"eventVersion": "1.08", "eventTime": when.strftime("%Y-%m-%dT%H:%M:%SZ"), "awsRegion": region, "eventID": self.digest("insight")[:36], "eventType": "AwsCloudTrailInsight", "recipientAccountId": ACCOUNT, "insightDetails": {"state": "Start", "eventSource": "autoscaling.amazonaws.com", "eventName": "CompleteLifecycleAction", "insightType": "ApiCallRateInsight"}, "eventCategory": "Insight"}]}, separators=(",", ":")),
                )
        return self

    def expect(self):
        with open(os.path.join(self.root, "expected.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.writelines(line + "\n" for line in sorted(self.answer))


def main():
    out = sys.argv[1]
    Maker(out, "rare").logs(files=1200, events=120, key_every=100, about_key=True).expect()
    Maker(out, "common").logs(files=1200, events=120, key_every=1, about_key=True).expect()
    Maker(out, "unused-key").logs(files=24, events=20, key_every=0, about_key=False).expect()
    Maker(out, "broken-file").logs(files=24, events=20, key_every=4, about_key=True)
    Maker(out, "no-logs").write("notes.txt", "s3 sync ...\n")
    hidden = Maker(out, "gitignored").logs(files=24, events=20, key_every=4, about_key=True)
    hidden.expect()
    hidden.write(".git/HEAD", "ref: refs/heads/main\n")
    hidden.write(".gitignore", "*.gz\n")


main()
