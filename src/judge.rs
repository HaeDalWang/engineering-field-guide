//! 채점. run과 check가 같은 코드를 쓴다.

use crate::def::{Case, Compare, Definition, Expect};
use crate::files::text_error;
use crate::record::{CandidateRecord, Status, Trial};
use crate::report::number;
use std::collections::HashMap;
use std::path::Path;

pub struct Verdict {
    pub pass: bool,
    pub expected: u64,
    pub missing: u64,
    pub extra: u64,
}

pub fn judge(
    case: &Case,
    expected: &[u8],
    output: &Path,
    exit_code: i32,
    timed_out: bool,
) -> Result<Verdict, String> {
    let expected: &[u8] = if case.expect == Expect::Error { b"" } else { expected };
    let output = std::fs::read(output).map_err(|e| text_error(output, e))?;
    let lines = |text| {
        <[u8]>::split(text, |&b| b == b'\n').map(<[u8]>::trim_ascii_end).filter(|l| !l.is_empty())
    };
    let mut left: HashMap<&[u8], u64> = HashMap::new();
    lines(expected).for_each(|line| *left.entry(line).or_default() += 1);
    let total = left.values().sum();
    let mut extra = 0;
    for line in lines(&output) {
        match left.get_mut(line) {
            Some(n) if *n > 0 => *n -= 1,
            _ => extra += 1,
        }
    }
    let missing = left.values().sum();
    let pass = !timed_out
        && match case.expect {
            Expect::Error => exit_code != 0,
            Expect::Match if exit_code != 0 => false,
            Expect::Match if case.compare == Compare::Lines => missing == 0 && extra == 0,
            Expect::Match => output == expected,
        };
    Ok(Verdict { pass, expected: total, missing, extra })
}

/// exit code가 0인 틀린 답이 정답과 어떻게 다른지.
fn difference(t: &Trial) -> String {
    let [expected, missing, extra] = [t.expected, t.missing, t.extra].map(|n| number(n as f64));
    match (t.missing, t.extra) {
        (0, 0) => "내용은 맞지만 줄 순서나 공백이 정답과 다릅니다".into(),
        (0, _) if t.expected == 0 => format!("0건이어야 하는데 {extra}건이 나왔습니다"),
        (0, _) => format!("정답 {expected}건은 모두 나왔지만 관계없는 {extra}건이 섞였습니다"),
        (m, 0) if m == t.expected => format!("정답 {expected}건이 하나도 나오지 않았습니다"),
        (_, 0) => format!("정답 {expected}건 중 {missing}건이 빠졌습니다"),
        _ => format!("정답 {expected}건 중 {missing}건이 빠졌고 관계없는 {extra}건이 섞였습니다"),
    }
}

fn describe(case: &Case, exit_code: i32, timed_out: bool, counts: Option<&Trial>) -> String {
    let what = if timed_out {
        "제한 시간 안에 끝나지 않았습니다".into()
    } else if case.expect == Expect::Error {
        "에러가 나야 하는데 나지 않았습니다 (exit code 0)".into()
    } else if exit_code != 0 {
        format!("에러로 끝났습니다 (exit code {exit_code})")
    } else {
        match counts {
            Some(t) => format!("{} (exit code 0)", difference(t)),
            None => "시간을 측정하는 중에 틀린 답이 나왔습니다".into(),
        }
    };
    format!("{}: {what}", case.short())
}

/// 저장된 실행과 시간 측정 회차에서 방법의 상태와 이유를 계산한다. 사용할 수 없는 방법은 부르지 않는다.
pub fn status(definition: &Definition, candidate: &CandidateRecord) -> (Status, Vec<String>) {
    let protocol = &definition.protocol;
    let mut reasons = Vec::new();
    for case in &definition.cases {
        let trials = candidate.trials.iter().filter(|t| t.case == case.id);
        let passed = trials.clone().filter(|t| t.pass).count();
        if (passed as f64) / f64::from(protocol.trials) + 1e-9 < protocol.min_pass_rate {
            reasons.push(match trials.into_iter().find(|t| !t.pass) {
                Some(t) => describe(case, t.exit_code, t.timed_out, Some(t)),
                None => format!("{}: 실행 기록이 모자랍니다", case.short()),
            });
        }
    }
    if let Some(round) = candidate.rounds.iter().find(|r| !r.correct) {
        reasons.push(match definition.cases.iter().find(|c| c.id == round.case) {
            Some(case) => describe(case, round.exit_code, round.timed_out, None),
            None => "시간을 측정하는 중에 틀린 답이 나왔습니다".into(),
        });
    }
    let status = if reasons.is_empty() { Status::Passed } else { Status::Failed };
    (status, reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_ignores_order_but_keeps_duplicates() {
        let path = std::env::temp_dir().join(format!("efg-judge-{}", std::process::id()));
        let case = Case { compare: Compare::Lines, ..Case::default() };
        let check = |output: &str| {
            std::fs::write(&path, output).unwrap();
            judge(&case, b"a\na\nb\n", &path, 0, false).unwrap()
        };
        assert!(check("b  \n\na\na").pass);
        let lost = check("a\nb\n");
        assert!(!lost.pass && lost.missing == 1 && lost.extra == 0);
        let added = check("a\na\nb\nb\n");
        assert!(!added.pass && added.missing == 0 && added.extra == 1);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn failure_texts_for_nothing_found_and_nothing_expected() {
        let case = Case { about: "로그 (설명)".into(), ..Case::default() };
        let text = |expected: u64, missing: u64, extra: u64| {
            let trial: Trial = serde_json::from_value(serde_json::json!({"case": "a", "trial": 1,
                "pass": false, "exit_code": 0, "timed_out": false, "wall_ms": 0, "cpu_ms": 0,
                "peak_memory_bytes": 0, "expected": expected, "missing": missing, "extra": extra,
                "stdout": "", "stderr": ""}))
            .unwrap();
            describe(&case, 0, false, Some(&trial))
        };
        assert_eq!(
            text(1200, 1200, 0),
            "로그: 정답 1,200건이 하나도 나오지 않았습니다 (exit code 0)"
        );
        assert_eq!(text(0, 0, 3), "로그: 0건이어야 하는데 3건이 나왔습니다 (exit code 0)");
    }
}
