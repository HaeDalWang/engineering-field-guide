//! 채점. run과 check가 같은 코드를 쓴다.

use crate::def::{Case, Compare, Definition, Expect};
use crate::files::text_error;
use crate::record::{CandidateRecord, Status, Trial};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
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
    let mut left: HashMap<&[u8], u64> = HashMap::new();
    let mut total = 0;
    for line in
        expected.split(|&b| b == b'\n').map(<[u8]>::trim_ascii_end).filter(|l| !l.is_empty())
    {
        *left.entry(line).or_default() += 1;
        total += 1;
    }
    // 출력은 한 줄씩 읽는다. 통째로 올리면 실행기의 메모리가 후보 측정값에 섞인다.
    let open =
        || std::fs::File::open(output).map(BufReader::new).map_err(|e| text_error(output, e));
    let (mut reader, mut line, mut extra) = (open()?, Vec::new(), 0);
    while reader.read_until(b'\n', &mut line).map_err(|e| text_error(output, e))? > 0 {
        let trimmed = line.trim_ascii_end();
        if !trimmed.is_empty() {
            match left.get_mut(trimmed) {
                Some(n) if *n > 0 => *n -= 1,
                _ => extra += 1,
            }
        }
        line.clear();
    }
    let missing = left.values().sum();
    let pass = !timed_out
        && match case.expect {
            Expect::Error => exit_code != 0,
            Expect::Match if exit_code != 0 => false,
            Expect::Match if case.compare == Compare::Lines => missing == 0 && extra == 0,
            Expect::Match => same_bytes(open()?, expected).map_err(|e| text_error(output, e))?,
        };
    Ok(Verdict { pass, expected: total, missing, extra })
}

fn same_bytes(mut reader: impl Read, mut expected: &[u8]) -> std::io::Result<bool> {
    let mut buffer = [0u8; 65536];
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            return Ok(expected.is_empty());
        }
        match expected.strip_prefix(&buffer[..n]) {
            Some(rest) => expected = rest,
            None => return Ok(false),
        }
    }
}

fn describe(case: &Case, exit_code: i32, timed_out: bool, counts: Option<&Trial>) -> String {
    let what = if timed_out {
        "제한 시간 안에 끝나지 않았다.".into()
    } else if case.expect == Expect::Error {
        "실패해야 하는데 정상 종료했다.".into()
    } else if exit_code != 0 {
        format!("종료 코드 {exit_code}로 실패했다.")
    } else {
        match counts {
            Some(t) if t.extra == 0 && t.missing > 0 => {
                format!("{}건 중 {}건을 빠뜨리고도 정상 종료했다.", t.expected, t.missing)
            }
            Some(t) if t.extra > 0 && t.missing == 0 => format!(
                "{}건은 모두 찾았지만 없는 {}건을 더한 채 정상 종료했다.",
                t.expected, t.extra
            ),
            Some(t) if t.extra > 0 => format!(
                "{}건 중 {}건을 빠뜨리고 없는 {}건을 더한 채 정상 종료했다.",
                t.expected, t.missing, t.extra
            ),
            Some(_) => "줄 순서나 공백이 정답과 다른데 정상 종료했다.".into(),
            None => "시간을 재는 중에 틀린 답을 냈다.".into(),
        }
    };
    format!("{} → {what}", case.about)
}

/// 저장된 시행과 판에서 후보의 상태와 이유를 계산한다. 사용할 수 없는 후보는 부르지 않는다.
pub fn status(definition: &Definition, candidate: &CandidateRecord) -> (Status, String) {
    let protocol = &definition.protocol;
    for case in &definition.cases {
        let trials = candidate.trials.iter().filter(|t| t.case == case.id);
        let passed = trials.clone().filter(|t| t.pass).count();
        if (passed as f64) / f64::from(protocol.trials) + 1e-9 < protocol.min_pass_rate {
            let reason = match trials.into_iter().find(|t| !t.pass) {
                Some(t) => describe(case, t.exit_code, t.timed_out, Some(t)),
                None => format!("{} → 시행 기록이 모자라다.", case.about),
            };
            return (Status::Failed, reason);
        }
    }
    if let Some(round) = candidate.rounds.iter().find(|r| !r.correct) {
        let reason = match definition.cases.iter().find(|c| c.id == round.case) {
            Some(case) => describe(case, round.exit_code, round.timed_out, None),
            None => "시간을 재는 중에 틀린 답을 냈다.".into(),
        };
        return (Status::Failed, reason);
    }
    (Status::Passed, "모든 케이스를 통과했다.".into())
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
}
