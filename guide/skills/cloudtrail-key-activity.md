# 에이전트 스킬: 액세스 키가 한 일 찾기

[cloudtrail-key-activity](../../skills/cloudtrail-key-activity/SKILL.md)는 [같은 이름의 글](../recipes/cloudtrail-key-activity.md)에서 확인한 방법을 에이전트가 바로 쓰게 한 스킬이다.
스킬 폴더를 프로젝트의 `.claude/skills/`에 복사하면, 유출된 키를 조사해 달라고 할 때 에이전트가 스스로 읽는다.

## 어떻게 시험했나

사람이 푼 것과 같은 로그, 같은 정답으로 에이전트에게 문제를 냈다. 지시문과 모델은 같고 스킬 폴더가 있느냐만 다르다.
에이전트는 빈 폴더에서 시작한다. 홈 폴더, 정답을 만드는 스크립트, 네트워크에는 닿지 못한다.

## 근거

<!-- efg eval=skill-cloudtrail-key-activity candidate=with-skill -->
<!-- /efg -->

## 알려진 한계

- 모델 하나, 문제 하나로 잰 결과다.
- 시험하다가 스킬의 스크립트가 macOS 샌드박스 안에서 멈추는 것을 찾아 고쳤다. 지금 근거는 고친 뒤의 것이다.
