//! 글을 받은 AI 에이전트가 아무것도 받지 않은 에이전트보다 나은지 본다.

use crate::def::Definition;
use crate::files;
use crate::guide;
use crate::record::Experiment;
use crate::report;
use crate::stats;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const WITHOUT: &str = "without-";
const WITH: &str = "with-";
const METRICS: [&str; 3] = ["pass_rate", "wall", "cost_usd"];
fn lost(who: &str) -> String {
    format!("{who} 에이전트가 아무 정보도 주지 않은 에이전트를 이기지 못했습니다.")
}

/// 이기려면 줄어야 하는 최소 비율, 높아져야 하는 최소 정답률
const BAR: f64 = 0.30;

pub struct Gate {
    /// 글의 테스트 결과 블록 끝에 붙일 부분
    pub section: Option<String>,
    pub problems: Vec<String>,
}

/// 테스트 기록 하나에서 기준(BAR)을 넘어 이긴 항목의 크기. 시간, 금액은 줄어든 %, 정답률은 높아진 %포인트.
#[derive(Default)]
struct Win {
    accuracy: Option<u32>,
    time: Option<u32>,
    cost: Option<u32>,
}

/// 소수점 아래는 버려서 실제보다 크게 말하지 않는다.
fn percent(ratio: f64) -> u32 {
    (ratio * 100.0 + 1e-9).floor().max(0.0) as u32
}

/// with가 이기면 Ok, 아니면 진 이유.
fn judge(
    e: &Experiment,
    with: &str,
    without: &str,
    passing: &BTreeSet<String>,
) -> Result<Win, String> {
    let counts =
        |id: &str| e.candidates.iter().find(|c| c.id == id).map_or((0, 1), stats::pass_counts);
    let (a, b) = (counts(with), counts(without));
    let mut small = Vec::new();
    let mut lost = Vec::new();
    // 정답률
    let gap = a.0 as f64 / a.1.max(1) as f64 - b.0 as f64 / b.1.max(1) as f64;
    let mut win = Win::default();
    if stats::pass_rate(e, passing).winner() == Some(with) {
        if gap + 1e-9 >= BAR {
            win.accuracy = Some(percent(gap));
        } else {
            small.push(format!(
                "정답률은 {}%포인트 높았습니다. {}%포인트 이상이어야 합니다",
                percent(gap),
                percent(BAR)
            ));
        }
    }
    // 시간, 금액. 이긴 쪽이 without이면 진 것이다.
    let mut worse = Vec::new();
    for (metric, label) in [("wall", "시간"), ("cost_usd", "금액")] {
        let winner = stats::compare(e, None, metric, passing).winner().map(str::to_owned);
        if winner.as_deref() == Some(without) {
            worse.push(match metric {
                "wall" => "시간이 더 깁니다",
                _ => "금액이 더 많습니다",
            });
            continue;
        }
        if winner.as_deref() != Some(with) {
            continue;
        }
        let medians = stats::medians(e, None, metric, passing);
        let (Some(x), Some(y)) = (medians.get(with), medians.get(without)) else { continue };
        if *x <= (1.0 - BAR + 1e-9) * y {
            *(if metric == "wall" { &mut win.time } else { &mut win.cost }) =
                Some(percent(1.0 - x / y));
        } else {
            small.push(format!(
                "{label}은 {}% 줄었습니다. {}% 이상이어야 합니다",
                percent(1.0 - x / y),
                percent(BAR)
            ));
        }
    }
    if win.accuracy.is_some()
        || (a.0 >= b.0 && (win.time.is_some() || win.cost.is_some()) && worse.is_empty())
    {
        return Ok(win);
    }
    if a.0 < b.0 {
        lost.push(format!(
            "정답 횟수가 적습니다 ({}번, 아무 정보도 주지 않은 쪽은 {}번)",
            a.0, b.0
        ));
    }
    lost.extend(worse.iter().map(|w| w.to_string()));
    lost.extend(small);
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

/// 모든 기록에서 이긴 항목만, 가장 작은 크기로 말한다.
fn least(wins: &[Win], pick: fn(&Win) -> Option<u32>) -> Option<u32> {
    wins.iter().map(pick).min().flatten()
}

fn sentence(wins: &[Win], who: &str) -> Option<String> {
    if let Some(points) = least(wins, |w| w.accuracy) {
        return Some(format!(
            "{who} 에이전트가 아무 정보도 주지 않은 에이전트보다 정답을 더 많이 맞혔습니다. 정답률이 {points}%포인트 높았습니다."
        ));
    }
    let time = least(wins, |w| w.time).map(|p| format!("시간을 {p}%"));
    let cost = least(wins, |w| w.cost).map(|p| format!("금액을 {p}%"));
    let both: Vec<String> = [time, cost].into_iter().flatten().collect();
    (!both.is_empty()).then(|| {
        format!("정답 횟수는 뒤지지 않았고, {who} 에이전트가 {} 줄였습니다.", both.join(", "))
    })
}

/// 에이전트에게만 가는 파일들의 (경로, 내용): guide.md와 skill/ 아래 글 파일
fn given_files(root: &Path, agent: &str) -> Result<Vec<(String, String)>, String> {
    let dir = root.join("evals").join(agent);
    let mut names = vec!["guide.md".to_string()];
    if dir.join("skill").is_dir() {
        let (found, _) = files::list_definition(&dir.join("skill"))?;
        names.extend(found.into_iter().map(|f| format!("skill/{f}")));
    }
    // 글이 아닌 파일은 읽지 못하므로 건너뛴다.
    Ok(names
        .into_iter()
        .filter_map(|n| fs::read_to_string(dir.join(&n)).ok().map(|text| (n, text)))
        .collect())
}

/// 에이전트에게 가는 글이 테스트 케이스의 정답을 그대로 담고 있으면 그 케이스와 파일
fn leaks(
    root: &Path,
    counted: &[&Experiment],
    definition: &Definition,
    agent: &str,
) -> Result<Vec<String>, String> {
    let given = given_files(root, agent)?;
    let mut found = Vec::new();
    for case in &definition.cases {
        for e in counted {
            let path = root
                .join("evidence")
                .join(&e.experiment_id)
                .join(format!("expected/{}.txt", case.id));
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let answer = guide::normalize(text.lines());
            // 비었거나 한 단어뿐인 정답(INCOMPLETE 등)은 글에 있어도 알려 주는 것이 아니다.
            if text.split_whitespace().count() <= 1 {
                continue;
            }
            if let Some((name, _)) = given.iter().find(|(_, t)| guide::contains(t, &answer)) {
                let message = format!(
                    "글의 예시가 케이스 {}의 정답을 그대로 보여 줍니다 (evals/{agent}/{name}). 다른 데이터로 예시를 바꾸세요",
                    case.id
                );
                if !found.contains(&message) {
                    found.push(message);
                }
            }
        }
    }
    Ok(found)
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
    problems.extend(leaks(root, &counted, &definition, agent)?);
    let who = if with == "with-skill" { "이 스킬을 준" } else { "이 글을 준" };
    let mut wins = Vec::new();
    for e in &counted {
        match judge(e, with, without, &passing) {
            Ok(win) => wins.push(win),
            Err(why) => problems.push(format!(
                "{who} 에이전트가 이기지 못했습니다 (테스트 기록 {}): {why}",
                e.experiment_id
            )),
        }
    }
    let verdict = if wins.len() == counted.len() && passing.contains(with) {
        sentence(&wins, who)
    } else {
        None
    };
    if wins.len() == counted.len() && verdict.is_none() {
        problems.push("테스트 기록마다 이긴 항목이 달라서 이겼다고 할 수 없습니다".into());
    }
    let mut section = format!("### AI 에이전트와 비교\n\n{}", verdict.unwrap_or_else(|| lost(who)));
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
