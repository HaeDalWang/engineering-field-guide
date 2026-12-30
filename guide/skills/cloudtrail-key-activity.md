# 에이전트 스킬: 액세스 키가 한 일 찾기

[cloudtrail-key-activity](../../skills/cloudtrail-key-activity/SKILL.md)는 [같은 이름의 글](../recipes/cloudtrail-key-activity.md)에서 확인한 방법을 에이전트가 바로 쓰게 한 스킬이다.
스킬 폴더를 프로젝트의 `.claude/skills/`에 복사하면, 유출된 키를 조사해 달라고 할 때 에이전트가 스스로 읽는다.

## 어떻게 시험했나

사람이 푼 것과 같은 로그, 같은 정답으로 에이전트에게 문제를 냈다. 지시문과 모델은 같고 스킬 폴더가 있느냐만 다르다.
에이전트는 빈 폴더에서 시작한다. 홈 폴더, 정답을 만드는 스크립트, 네트워크에는 닿지 못한다.

## 근거

<!-- efg eval=skill-cloudtrail-key-activity candidate=with-skill -->
**검증 등급 L3: 비교 평가됨**

**macOS 27.2.1 · Apple M5** · 2026-12-30 · [실험 기록](../../evidence/skill-cloudtrail-key-activity-20261230T001333Z/report.md)

- 정답률: `without-skill` 15번 중 15번, `with-skill` 15번 중 15번. 차이를 확인하지 못했다.
- 모든 방법이 맞게 답한 실행만 짝지어 비교했다(모든 상황을 합침)
  - 시간: 가장 빠른 방법은 `with-skill`(11.09초), 다음은 `without-skill`(37.40초). 15판을 모두 이겼다.
  - `input_tokens`: 값이 가장 낮은 방법은 `with-skill`(71,025), 다음은 `without-skill`(329,195). 15판을 모두 이겼다.
  - `output_tokens`: 값이 가장 낮은 방법은 `with-skill`(1,915), 다음은 `without-skill`(7,777). 15판을 모두 이겼다.

맞게 답한 방법: `without-skill`, `with-skill`
<!-- /efg -->

## 알려진 한계

- 모델 하나, 문제 하나로 잰 결과다.
- 시험하다가 스킬의 스크립트가 macOS 샌드박스 안에서 멈추는 것을 찾아 고쳤다. 지금 근거는 고친 뒤의 것이다.
