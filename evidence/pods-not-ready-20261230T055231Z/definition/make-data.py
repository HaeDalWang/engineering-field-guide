#!/usr/bin/env python3
"""`kubectl get pods -A -o json` 모양의 가짜 Pod 목록과 정답을 만든다. 사용법: make-data.py OUT

실제 클러스터의 출력은 쓰지 않는다. 정답은 Pod을 만드는 자리에서 listed= 로 정한다.
비교할 방법을 돌려서 정답을 만들지 않는다.

정답에 넣는 Pod: phase가 Running이고, 삭제 중이 아니고(deletionTimestamp 없음),
Ready condition이 True가 아닌 Pod.
"""

import json
import os
import sys

TIME = "2026-12-01T00:00:00Z"


def container(name, ready=True, state="running", restarts=0):
    states = {
        "running": {"running": {"startedAt": TIME}},
        "crash": {"waiting": {"reason": "CrashLoopBackOff"}},
        "pulling": {"waiting": {"reason": "ImagePullBackOff"}},
        "done": {"terminated": {"exitCode": 0, "reason": "Completed"}},
        "error": {"terminated": {"exitCode": 1, "reason": "Error"}},
    }
    return {"name": name, "image": f"registry.example.com/{name}:1.0", "ready": ready,
            "restartCount": restarts, "started": state == "running", "state": states[state]}


class Case:
    def __init__(self):
        self.pods = []
        self.answer = []

    def pod(self, namespace, name, *, listed, containers, phase="Running", ready=None,
            sidecars=(), gates=(), deleting=False):
        """ready는 Ready condition의 값이다. 적지 않으면 모든 컨테이너의 ready를 따른다."""
        all_ready = all(c["ready"] for c in [*containers, *sidecars])
        ready = all_ready if ready is None else ready
        flag = lambda value: "True" if value else "False"
        conditions = [
            {"type": "PodScheduled", "status": flag(phase != "Pending")},
            {"type": "Initialized", "status": "True"},
            {"type": "ContainersReady", "status": flag(all_ready)},
            {"type": "Ready", "status": flag(ready)},
        ]
        conditions += [{"type": kind, "status": flag(value)} for kind, value in gates]
        metadata = {"name": name, "namespace": namespace, "creationTimestamp": TIME}
        if deleting:
            metadata["deletionTimestamp"] = "2026-12-02T00:00:00Z"
            metadata["deletionGracePeriodSeconds"] = 30
        spec = {"nodeName": "node-1.example.com",
                "containers": [{"name": c["name"], "image": c["image"]} for c in containers]}
        status = {"phase": phase, "conditions": conditions,
                  "containerStatuses": list(containers)}
        if sidecars:
            spec["initContainers"] = [
                {"name": c["name"], "image": c["image"], "restartPolicy": "Always"} for c in sidecars]
            status["initContainerStatuses"] = list(sidecars)
        if gates:
            spec["readinessGates"] = [{"conditionType": kind} for kind, _ in gates]
        if phase == "Pending":
            del spec["nodeName"]
            del status["containerStatuses"]
            status["conditions"] = [{"type": "PodScheduled", "status": "False",
                                     "reason": "Unschedulable"}]
        self.pods.append({"apiVersion": "v1", "kind": "Pod", "metadata": metadata,
                          "spec": spec, "status": status})
        if listed:
            self.answer.append((namespace, name))

    def healthy(self, namespace, app, count):
        for n in range(count):
            # 정상: Running이고 Ready다.
            self.pod(namespace, f"{app}-{n}", listed=False, containers=[container(app)])

    def text(self):
        # kubectl은 namespace, 이름 순서로 돌려준다.
        items = sorted(self.pods, key=lambda p: (p["metadata"]["namespace"], p["metadata"]["name"]))
        doc = {"apiVersion": "v1", "items": items, "kind": "List", "metadata": {"resourceVersion": ""}}
        return json.dumps(doc, indent=4) + "\n"


def mixed():
    c = Case()
    c.healthy("shop", "web", 12)
    c.healthy("kube-system", "dns", 2)
    # 정답: CrashLoopBackOff여도 phase는 Running이고 Ready가 아니다.
    c.pod("shop", "cart-0", listed=True, containers=[container("cart", False, "crash", 17)])
    # 정답: 컨테이너는 실행 중인데 readiness probe가 실패한다.
    c.pod("shop", "search-0", listed=True, containers=[container("search", False)])
    # 정답: 컨테이너 2개 중 1개가 준비되지 않았다.
    c.pod("shop", "pay-0", listed=True, containers=[container("pay"), container("proxy", False)])
    # 정답: 컨테이너 2개가 모두 준비되지 않았다. 결과에는 한 번만 나와야 한다.
    c.pod("batch", "sync-0", listed=True,
          containers=[container("sync", False), container("push", False)])
    # 정답: 다른 namespace에 같은 이름의 정상 Pod이 있다.
    c.pod("staging", "web-0", listed=True, containers=[container("web", False)])
    # 정답: restartPolicy가 Never인 Pod에서 컨테이너 하나는 끝났고 하나는 실행 중이다.
    c.pod("batch", "report-0", listed=True,
          containers=[container("report", False, "done"), container("upload")])
    # 제외: phase가 Pending이다. kubectl에도 Running으로 나오지 않는다.
    c.pod("shop", "big-0", listed=False, phase="Pending", containers=[container("big", False)])
    # 제외: 끝난 Job이다. ready는 false지만 phase가 Succeeded다.
    c.pod("batch", "migrate-0", listed=False, phase="Succeeded",
          containers=[container("migrate", False, "done")])
    # 제외: 실패로 끝났다. phase가 Failed다.
    c.pod("batch", "import-0", listed=False, phase="Failed",
          containers=[container("import", False, "error")])
    return c


def sidecar():
    c = Case()
    c.healthy("shop", "web", 3)
    # 정상: sidecar도 준비됐다.
    c.pod("shop", "api-0", listed=False, containers=[container("api")],
          sidecars=[container("log-agent")])
    # 정답: 앱 컨테이너는 준비됐지만 sidecar가 준비되지 않았다.
    c.pod("shop", "api-1", listed=True, containers=[container("api")],
          sidecars=[container("log-agent", False)])
    return c


def readiness_gate():
    c = Case()
    c.healthy("shop", "web", 3)
    gate = "www.example.com/load-balancer"
    # 정상: 컨테이너가 준비됐고 gate도 True다.
    c.pod("shop", "front-0", listed=False, containers=[container("front")], gates=[(gate, True)])
    # 정답: 컨테이너는 모두 준비됐지만 gate가 False라서 Ready가 False다.
    c.pod("shop", "front-1", listed=True, containers=[container("front")], gates=[(gate, False)],
          ready=False)
    return c


def node_lost():
    c = Case()
    c.healthy("shop", "web", 3)
    # 정답 2개: 노드와 연결이 끊기면 node controller가 Pod의 Ready만 False로 바꾼다.
    # containerStatuses의 ready는 true로 남는다.
    c.pod("shop", "queue-0", listed=True, containers=[container("queue")], ready=False)
    c.pod("shop", "worker-0", listed=True, containers=[container("worker")], ready=False)
    return c


def terminating():
    c = Case()
    c.healthy("shop", "web", 3)
    # 정답: 삭제 중이 아닌데 준비되지 않았다.
    c.pod("shop", "cart-0", listed=True, containers=[container("cart", False)])
    # 제외 2개: 삭제 중이다. kubectl의 STATUS에는 Terminating으로 나온다.
    c.pod("shop", "web-old-0", listed=False, containers=[container("web", False)], deleting=True)
    c.pod("shop", "web-old-1", listed=False, containers=[container("web")], ready=False,
          deleting=True)
    return c


def all_ready():
    c = Case()
    c.healthy("shop", "web", 8)
    # 제외: 끝난 Job과 Pending Pod. Running Pod은 모두 준비됐다.
    c.pod("batch", "migrate-0", listed=False, phase="Succeeded",
          containers=[container("migrate", False, "done")])
    c.pod("shop", "big-0", listed=False, phase="Pending", containers=[container("big", False)])
    return c


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as file:
        file.write(text)


def main(out):
    cases = {"mixed": mixed(), "sidecar": sidecar(), "readiness-gate": readiness_gate(),
             "node-lost": node_lost(), "terminating": terminating(), "all-ready": all_ready()}
    for name, case in cases.items():
        write(f"{out}/{name}/input/pods.json", case.text())
        write(f"{out}/{name}/expected.txt",
              "".join(f"{ns}/{pod}\n" for ns, pod in sorted(case.answer)))
    # 에러가 나야 하는 입력: kubectl이 실패해서 빈 파일만 남은 경우, 저장하다 끊긴 경우.
    write(f"{out}/empty-file/input/pods.json", "")
    whole = cases["mixed"].text()
    write(f"{out}/cut-file/input/pods.json", whole[: len(whole) // 2])


if __name__ == "__main__":
    main(sys.argv[1])
