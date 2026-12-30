//! evals/<id>/eval.toml 의 모양과 검사.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// 빠진 칸은 빈 값으로 읽는다. 그래야 검사가 문제를 한 번에 모두 말할 수 있다.
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Definition {
    pub title: String,
    pub limitations: Vec<String>,
    pub problem: Option<Problem>,
    pub dataset: Dataset,
    pub protocol: Protocol,
    pub env: BTreeMap<String, String>,
    pub metrics: Vec<Metric>,
    pub cases: Vec<Case>,
    pub candidates: Vec<Candidate>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Problem {
    pub description: String,
    pub scenario: String,
    pub goal: String,
    pub success: String,
    pub failure: String,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Dataset {
    pub id: String,
    pub source: String,
    pub rights: String,
    pub traits: String,
    pub generate: String,
    pub prepare: Option<String>,
    pub sha256: String,
}

#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Protocol {
    pub trials: u32,
    pub rounds: u32,
    pub jobs: u32,
    pub timeout_seconds: u64,
    pub min_pass_rate: f64,
    pub pass_env: Vec<String>,
}

impl Default for Protocol {
    fn default() -> Self {
        Protocol {
            trials: 0,
            rounds: 0,
            jobs: 1,
            timeout_seconds: 60,
            min_pass_rate: 1.0,
            pass_env: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Default, PartialEq, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Metric {
    pub name: String,
    pub why: String,
}

#[derive(Deserialize, Default, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Expect {
    #[default]
    Match,
    Error,
}

#[derive(Deserialize, Default, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Compare {
    #[default]
    Exact,
    Lines,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Case {
    pub id: String,
    /// 케이스 목록에는 전부 적는다. 표의 머리, 실패 이유, 표 아래 말에는 ` (` 앞부분만 쓴다.
    pub about: String,
    pub expect: Expect,
    pub compare: Compare,
    pub timed: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Candidate {
    pub id: String,
    pub about: String,
    pub tools: BTreeMap<String, String>,
    pub run: String,
}

impl Case {
    pub fn short(&self) -> &str {
        self.about.split(" (").next().unwrap_or_default()
    }
}

impl Definition {
    pub fn lists(&self, metric: &str) -> bool {
        self.metrics.iter().any(|m| m.name == metric)
    }
}

pub fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn parse(text: &str) -> Result<Definition, String> {
    let definition: Definition =
        toml::from_str(text).map_err(|e| format!("eval.toml을 읽지 못했습니다: {e}"))?;
    let problems = validate(&definition);
    if problems.is_empty() {
        Ok(definition)
    } else {
        Err(format!(
            "eval.toml에 문제가 {}개 있습니다:\n  {}",
            problems.len(),
            problems.join("\n  ")
        ))
    }
}

fn validate(d: &Definition) -> Vec<String> {
    let mut problems = Vec::new();
    let s = &d.dataset;
    let mut texts: Vec<(String, &str)> = Vec::new();
    let mut text = |key: String, value| texts.push((key, value));
    for (key, value) in [("title", &d.title), ("dataset.id", &s.id), ("dataset.source", &s.source)]
    {
        text(key.into(), value);
    }
    for (key, value) in [("rights", &s.rights), ("traits", &s.traits), ("generate", &s.generate)] {
        text(format!("dataset.{key}"), value);
    }
    text("dataset.sha256".into(), &s.sha256);
    for (i, value) in d.limitations.iter().enumerate() {
        text(format!("limitations[{i}]"), value);
    }
    if let Some(p) = &d.problem {
        text("problem.description".into(), &p.description);
        text("problem.scenario".into(), &p.scenario);
        text("problem.goal".into(), &p.goal);
        text("problem.success".into(), &p.success);
        text("problem.failure".into(), &p.failure);
    }
    if let Some(prepare) = &s.prepare {
        text("dataset.prepare".into(), prepare);
    }
    for (i, name) in d.protocol.pass_env.iter().enumerate() {
        text(format!("protocol.pass_env[{i}]"), name);
    }
    for (name, value) in &d.env {
        text(format!("env.{name}"), value);
    }
    for (i, m) in d.metrics.iter().enumerate() {
        text(format!("metrics[{i}].name"), &m.name);
        text(format!("metrics[{i}].why"), &m.why);
    }
    for (i, c) in d.cases.iter().enumerate() {
        text(format!("cases[{i}].about"), &c.about);
    }
    for (i, c) in d.candidates.iter().enumerate() {
        text(format!("candidates[{i}].about"), &c.about);
        text(format!("candidates[{i}].run"), &c.run);
        for (name, command) in &c.tools {
            text(format!("candidates[{i}].tools.{name}"), command);
        }
    }
    for (key, value) in texts {
        if value.trim().is_empty() {
            problems.push(format!("{key}: 비어 있습니다"));
        }
    }

    check_ids("cases", d.cases.iter().map(|c| c.id.as_str()), &mut problems);
    check_ids("candidates", d.candidates.iter().map(|c| c.id.as_str()), &mut problems);
    for (i, c) in d.candidates.iter().enumerate() {
        if c.tools.is_empty() {
            problems.push(format!("candidates[{i}].tools: 도구가 하나 이상 있어야 합니다"));
        }
    }
    let p = &d.protocol;
    let timed = d.cases.iter().any(|c| c.timed);
    let bad_sha = s.sha256.len() != 64 || !s.sha256.bytes().all(|b| b.is_ascii_hexdigit());
    for (bad, message) in [
        (d.cases.is_empty(), "cases: 하나 이상 있어야 합니다"),
        (d.candidates.is_empty(), "candidates: 하나 이상 있어야 합니다"),
        (d.metrics.is_empty(), "metrics: 하나 이상 있어야 합니다"),
        (p.trials < 1, "protocol.trials: 1 이상이어야 합니다"),
        (p.jobs < 1, "protocol.jobs: 1 이상이어야 합니다"),
        (p.timeout_seconds < 1, "protocol.timeout_seconds: 1 이상이어야 합니다"),
        (
            !(p.min_pass_rate > 0.0 && p.min_pass_rate <= 1.0),
            "protocol.min_pass_rate: 0보다 크고 1 이하여야 합니다",
        ),
        (
            (p.rounds > 0) != timed,
            "protocol.rounds: timed = true인 케이스가 있으면 1 이상, 없으면 0이어야 합니다",
        ),
        (bad_sha, "dataset.sha256: 16진수 64자리여야 합니다"),
    ] {
        if bad {
            problems.push(message.into());
        }
    }
    let mut shorts = BTreeSet::new();
    for (i, c) in d.cases.iter().enumerate() {
        if !c.about.trim().is_empty() && !shorts.insert(c.short()) {
            problems.push(format!(
                "cases[{i}].about: 괄호 앞 이름이 다른 케이스와 같습니다: \"{}\"",
                c.short()
            ));
        }
        if c.timed && c.expect == Expect::Error {
            problems.push(format!(
                "cases[{i}].timed: expect = \"error\"인 케이스는 시간을 측정할 수 없습니다"
            ));
        }
    }
    problems
}

fn check_ids<'a>(key: &str, ids: impl Iterator<Item = &'a str>, problems: &mut Vec<String>) {
    let mut seen = BTreeSet::new();
    for (i, id) in ids.enumerate() {
        if !is_id(id) {
            problems.push(format!("{key}[{i}].id: 소문자, 숫자, - 만 쓸 수 있습니다: \"{id}\""));
        } else if !seen.insert(id) {
            problems.push(format!("{key}[{i}].id: \"{id}\"가 두 번 나옵니다"));
        }
    }
}
