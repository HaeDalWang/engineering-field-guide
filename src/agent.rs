//! 글을 받은 AI 에이전트가 아무것도 받지 않은 에이전트보다 나은지 본다.

use crate::def::Definition;
use crate::guide;
use crate::record::Experiment;
use crate::report;
use crate::stats;
use std::collections::BTreeSet;
use std::path::Path;

const WITHOUT: &str = "without-";
const WITH: &str = "with-";
const METRICS: [&str; 3] = ["pass_rate", "wall", "cost_usd"];
const LOST: &str = "이 글을 준 에이전트가 아무 정보도 주지 않은 에이전트를 이기지 못했습니다.";

pub struct Gate {
    /// 글의 테스트 결과 블록 끝에 붙일 부분
    pub section: Option<String>,
    pub problems: Vec<String>,
}

/// 테스트 기록 하나에서 이긴 항목
#[derive(Default)]
struct Win {
    accuracy: bool,
    time: bool,
    cost: bool,
}

/// with가 이기면 Ok, 아니면 진 이유.
fn judge(
    e: &Experiment,
    with: &str,
    without: &str,
    passing: &BTreeSet<String>,
) -> Result<Win, String> {
    let count =
        |id: &str| e.candidates.iter().find(|c| c.id == id).map_or(0, |c| stats::pass_counts(c).0);
    // (with가 1위, without이 1위)
    let lead = |metric: &str| {
        let verdict = stats::compare(e, None, metric, passing);
        (verdict.winner() == Some(with), verdict.winner() == Some(without))
    };
    let accuracy = stats::pass_rate(e, passing).winner() == Some(with);
    let ((time, slower), (cost, dearer)) = (lead("wall"), lead("cost_usd"));
    let (a, b) = (count(with), count(without));
    if accuracy || (a >= b && (time || cost) && !slower && !dearer) {
        return Ok(Win { accuracy, time, cost });
    }
    let mut lost = Vec::new();
    if a < b {
        lost.push(format!("정답 횟수가 적습니다 ({a}번, 아무 정보도 주지 않은 쪽은 {b}번)"));
    }
    if slower {
        lost.push("시간이 더 깁니다".into());
    }
    if dearer {
        lost.push("금액이 더 많습니다".into());
    }
    if lost.is_empty() {
        lost.push("뚜렷한 차이가 없습니다".into());
    }
    Err(lost.join(", "))
}

/// 에이전트 테스트의 모양: (without 방법, with 방법). 맞지 않으면 무엇이 빠졌는지.
fn shape(definition: &Definition) -> Result<(&str, &str), String> {
    let ids: Vec<&str> = definition.candidates.iter().map(|c| c.id.as_str()).collect();
    let pair = match ids[..] {
        [a, b] if a.starts_with(WITHOUT) && b == format!("{WITH}{}", &a[WITHOUT.len()..]) => (a, b),
        [b, a] if a.starts_with(WITHOUT) && b == format!("{WITH}{}", &a[WITHOUT.len()..]) => (a, b),
        _ => {
            return Err("에이전트 테스트에는 방법이 정확히 두 개 있어야 합니다. `without-이름`과 `with-이름`(같은 이름)입니다".into());
        }
    };
    match METRICS.iter().find(|m| !definition.lists(m)) {
        Some(m) => Err(format!("에이전트 테스트의 metrics에 `{m}`이 없습니다")),
        None => Ok(pair),
    }
}

fn sentence(wins: &[Win]) -> Option<&'static str> {
    if wins.iter().all(|w| w.accuracy) {
        return Some(
            "이 글을 준 에이전트가 아무 정보도 주지 않은 에이전트보다 정답을 더 많이 맞혔습니다.",
        );
    }
    match (wins.iter().all(|w| w.time), wins.iter().all(|w| w.cost)) {
        (true, true) => Some(
            "정답 횟수는 뒤지지 않았고, 이 글을 준 에이전트가 시간이 더 짧고 금액이 더 적었습니다.",
        ),
        (true, false) => {
            Some("정답 횟수는 뒤지지 않았고, 이 글을 준 에이전트가 시간이 더 짧았습니다.")
        }
        (false, true) => {
            Some("정답 횟수는 뒤지지 않았고, 이 글을 준 에이전트가 금액이 더 적었습니다.")
        }
        (false, false) => None,
    }
}

/// same이 true이면 agent가 글의 본문 테스트와 같아서 표를 다시 싣지 않는다.
pub fn gate(
    root: &Path,
    evidence: &[Experiment],
    agent: &str,
    same: bool,
    depth: usize,
) -> Result<Gate, String> {
    let (definition, counted, _) = guide::counting(root, evidence, agent)?;
    let mut problems = Vec::new();
    let (without, with) = match shape(&definition) {
        Ok(pair) => pair,
        Err(message) => return Ok(Gate { section: None, problems: vec![message] }),
    };
    if counted.is_empty() {
        let message = format!(
            "지금 테스트 정의로 실행한 기록이 없습니다. `efg run {agent}` 명령을 실행하세요"
        );
        return Ok(Gate { section: None, problems: vec![message] });
    }
    let passing = report::passing(&definition, &counted);
    if !passing.contains(with) {
        problems.push(format!("`{with}` 방법이 모든 기록에서 통과해야 합니다"));
    }
    if !counted.iter().any(|e| e.committed_before_run) {
        problems.push("테스트 정의를 커밋한 뒤에 실행한 기록이 있어야 합니다".into());
    }
    let mut wins = Vec::new();
    for e in &counted {
        match judge(e, with, without, &passing) {
            Ok(win) => wins.push(win),
            Err(why) => problems.push(format!(
                "이 글을 준 에이전트가 이기지 못했습니다 (테스트 기록 {}): {why}",
                e.experiment_id
            )),
        }
    }
    let verdict =
        if wins.len() == counted.len() && passing.contains(with) { sentence(&wins) } else { None };
    if wins.len() == counted.len() && verdict.is_none() {
        problems.push("테스트 기록마다 이긴 항목이 달라서 이겼다고 할 수 없습니다".into());
    }
    let mut section = format!("### AI 에이전트와 비교\n\n{}", verdict.unwrap_or(LOST));
    if !same {
        let about = |id: &str| {
            definition.candidates.iter().find(|c| c.id == id).map_or("", |c| c.about.as_str())
        };
        section += &format!(
            "\n\n비교한 방법: `{without}`: {}, `{with}`: {}\n\n",
            about(without),
            about(with)
        );
        let prefix = "../".repeat(depth);
        section += report::environments(&definition, &counted, &passing, Some(&prefix), &mut false)
            .trim_end();
    }
    Ok(Gate { section: Some(section), problems })
}
