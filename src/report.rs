//! 사람이 읽는 글: 테스트 결과 블록의 요약과 report.md.

use crate::def::{Definition, Expect};
use crate::judge;
use crate::record::{CandidateRecord, Experiment, Status};
use crate::stats::{self, TIMED_METRICS, Verdict};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// 주어진 테스트 기록 모두에서 통과한 방법. 쓸 수 있었던 테스트 기록이 하나는 있어야 한다.
pub fn passing(definition: &Definition, experiments: &[&Experiment]) -> BTreeSet<String> {
    let ids = definition.candidates.iter().map(|c| c.id.clone());
    ids.filter(|id| {
        let mut available =
            records(experiments, id).filter(|(_, c)| c.status != Status::Unavailable).peekable();
        available.peek().is_some() && available.all(|(_, c)| c.status == Status::Passed)
    })
    .collect()
}

fn records<'a>(
    experiments: &[&'a Experiment],
    id: &str,
) -> impl Iterator<Item = (&'a Experiment, &'a CandidateRecord)> {
    experiments.iter().filter_map(move |e| Some((*e, e.candidates.iter().find(|c| c.id == id)?)))
}

pub fn environment(e: &Experiment) -> String {
    let env = &e.environment;
    let cpu = if env.cpu == "알 수 없음" { &env.arch } else { &env.cpu };
    let container = if env.container { " · 컨테이너" } else { "" };
    format!("{} {} · {cpu}{container}", env.os_name, env.os_version)
}

fn time(ms: f64) -> String {
    if ms >= 10.0 { format!("{:.2}초", ms / 1000.0) } else { format!("{ms:.1}ms") }
}

fn memory(bytes: f64) -> String {
    let gb = bytes / 1_073_741_824.0;
    if gb < 1.0 {
        return format!("{:.1}MB", bytes / 1_048_576.0);
    }
    if gb.fract() == 0.0 { format!("{gb:.0}GB") } else { format!("{gb:.1}GB") }
}

/// 정수와 1,000 이상인 값은 소수점 없이 세 자리마다 쉼표를 넣는다.
pub fn number(value: f64) -> String {
    if value.fract() != 0.0 && value.abs() < 1000.0 {
        return format!("{value:.3}");
    }
    let mut text = format!("{value:.0}");
    let first = usize::from(value < 0.0);
    let mut at = text.len();
    while at > first + 3 {
        at -= 3;
        text.insert(at, ',');
    }
    text
}

fn amount(metric: &str, value: f64, floor: u64) -> String {
    match metric {
        "peak_memory" if value <= floor as f64 => format!("{} 이하", memory(value)),
        "peak_memory" => memory(value),
        "wall" | "cpu" => time(value),
        "cost_usd" => format!("${value:.4}"),
        _ => number(value),
    }
}

fn label(metric: &str) -> String {
    match metric {
        "wall" => "시간".into(),
        "cpu" => "CPU 시간".into(),
        "peak_memory" => "최대 메모리".into(),
        "input_tokens" => "입력 토큰".into(),
        "output_tokens" => "출력 토큰".into(),
        "cost_usd" => "금액".into(),
        "pass_rate" => "정답률".into(),
        "correct" => "정답 여부".into(),
        reported => format!("`{reported}`"),
    }
}

/// 같은 환경의 테스트 기록들에서 (1위, 표 아래에 적을 말). 테스트 기록마다 1위가 다르면 아무도 표시하지 않는다.
/// 실패한 방법이 앞서도 표시하지 않는다. full(report.md)에서는 1위가 있어도 전적을 적는다.
fn place(
    name: &str,
    group: &[&Experiment],
    full: bool,
    allowed: &BTreeSet<String>,
    verdict: impl Fn(&Experiment) -> Verdict,
) -> (Option<String>, Option<String>) {
    let Some(last) = group.last() else { return (None, None) };
    let newest = verdict(last);
    if group.iter().any(|e| verdict(e).winner() != newest.winner()) {
        return (None, Some(format!("{name}: {}", disagreement(group.len()))));
    }
    if newest.winner().is_some_and(|id| !allowed.contains(id)) {
        return (
            None,
            Some(format!("{name}: 실패한 방법이 가장 앞서서 1위를 표시하지 않았습니다.")),
        );
    }
    let remark = match &newest {
        Verdict::Winner { id, wins, samples } => {
            full.then(|| format!("{name} 1위: `{id}` ({samples}번 중 {wins}번 앞섬)"))
        }
        Verdict::Single => Some(format!("{name}: 비교할 방법이 하나뿐입니다.")),
        Verdict::TooFew => {
            Some(format!("{name}: 측정 횟수가 10번보다 적어서 비교하지 않았습니다."))
        }
        Verdict::TooShort => {
            Some(format!("{name}: 너무 빨리 끝나서(중앙값 20ms 미만) 비교하지 않았습니다."))
        }
        Verdict::Unclear => Some(format!("{name}: 뚜렷한 1위가 없습니다.")),
        Verdict::Nobody | Verdict::Higher(_) => None,
    };
    (newest.winner().map(String::from), remark)
}

fn disagreement(experiments: usize) -> String {
    format!("같은 환경에서 {experiments}번 테스트한 결과가 서로 달라서 1위를 표시하지 않았습니다.")
}

/// 정답률의 (1위, 표 아래에 적을 말). 모두의 횟수가 같으면 적을 말이 없다.
fn accuracy(group: &[&Experiment], allowed: &BTreeSet<String>) -> (Option<String>, Option<String>) {
    let Some(last) = group.last() else { return (None, None) };
    let newest = stats::pass_rate(last, allowed);
    if group.iter().any(|e| stats::pass_rate(e, allowed).winner() != newest.winner()) {
        return (None, Some(format!("정답: {}", disagreement(group.len()))));
    }
    let ran = last.candidates.iter().filter(|c| c.status != Status::Unavailable);
    let counts: BTreeSet<(u64, u64)> = ran.map(stats::pass_counts).collect();
    let remark = match &newest {
        _ if counts.len() < 2 => None,
        Verdict::Higher(_) => {
            Some("정답: 굵은 숫자는 우연이라고 보기 어려운 차이입니다(Fisher 검정 p < 0.05).")
        }
        Verdict::Unclear => Some("정답: 차이가 우연일 수 있어서 1위를 표시하지 않았습니다."),
        Verdict::TooFew => Some("정답: 실행 횟수가 10번보다 적어서 비교하지 않았습니다."),
        _ => None,
    };
    (newest.winner().map(String::from), remark.map(String::from))
}

fn bold(text: String, wanted: bool) -> String {
    if wanted { format!("**{text}**") } else { text }
}

/// 한 환경의 표와 그 아래 말. 메모리를 상한으로만 적은 칸이 있으면 upper_bound를 켠다.
fn results(
    definition: &Definition,
    group: &[&Experiment],
    allowed: &BTreeSet<String>,
    full: bool,
    upper_bound: &mut bool,
    out: &mut String,
) {
    let Some(newest) = group.last() else { return };
    let rounds = definition.protocol.rounds;
    let cases: Vec<_> = match rounds {
        0 => vec![None],
        _ => definition.cases.iter().filter(|c| c.timed).map(Some).collect(),
    };
    let mut head = vec!["방법".to_string()];
    let mut remarks = Vec::new();
    let rate = definition.lists("pass_rate").then(|| {
        head.push("정답".into());
        let (first, remark) = accuracy(group, allowed);
        remarks.extend(remark);
        first
    });
    let mut columns = Vec::new();
    for metric in stats::paired_metrics(definition) {
        for case in &cases {
            let id = case.map(|c| c.id.as_str());
            let (title, name) = match case {
                Some(c) => (
                    format!("{}: {}", label(metric), c.short()),
                    format!("{} ({})", label(metric), c.short()),
                ),
                None => (label(metric), label(metric)),
            };
            head.push(title);
            let (first, remark) =
                place(&name, group, full, allowed, |e| stats::compare(e, id, metric, allowed));
            remarks.extend(remark);
            columns.push((metric, stats::medians(newest, id, metric, allowed), first));
        }
    }
    let mut rows = Vec::new();
    for c in &definition.candidates {
        let Some(record) = newest.candidates.iter().find(|r| r.id == c.id) else { continue };
        let passed = allowed.contains(&c.id);
        // 시간을 측정할 때 실패한 방법은 비교할 값이 없다. 정답률은 모두 비교하므로 그때는 남긴다.
        if record.status == Status::Unavailable || (rounds > 0 && !passed && rate.is_none()) {
            continue;
        }
        let mut row = vec![format!("`{}`{}", c.id, if passed { "" } else { " (실패)" })];
        if let Some(first) = &rate {
            let (right, runs) = stats::pass_counts(record);
            row.push(bold(format!("{runs}번 중 {right}번"), first.as_ref() == Some(&c.id)));
        }
        for (metric, medians, first) in &columns {
            let floor = newest.environment.memory_floor_bytes;
            row.push(match medians.get(c.id.as_str()) {
                Some(&value) => {
                    *upper_bound |= *metric == "peak_memory" && value <= floor as f64;
                    bold(amount(metric, value, floor), first.as_ref() == Some(&c.id))
                }
                None => "-".into(),
            });
        }
        rows.push(row);
    }
    table(out, &head, &rows);
    out.push('\n');
    if !remarks.is_empty() {
        remarks.iter().for_each(|r| _ = writeln!(out, "- {r}"));
        out.push('\n');
    }
}

/// 환경마다 제목 줄과 측정 표. 메모리를 상한으로만 적은 칸이 있으면 upper_bound를 켠다.
pub fn environments(
    definition: &Definition,
    experiments: &[&Experiment],
    allowed: &BTreeSet<String>,
    link_prefix: Option<&str>,
    upper_bound: &mut bool,
) -> String {
    let measured = !stats::paired_metrics(definition).is_empty() || definition.lists("pass_rate");
    let mut groups: Vec<(String, Vec<&Experiment>)> = Vec::new();
    for &e in experiments.iter().rev() {
        let key = environment(e);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, group)) => group.insert(0, e),
            None => groups.push((key, vec![e])),
        }
    }
    let mut tables = String::new();
    for (env, group) in &groups {
        let Some(newest) = group.last() else { continue };
        let date = newest.started_at.get(..10).unwrap_or_default();
        let link = link_prefix.map_or(String::new(), |p| {
            format!(" · [테스트 기록]({p}evidence/{}/report.md)", newest.experiment_id)
        });
        let _ = writeln!(tables, "**{env}** · {date}{link}\n");
        if measured {
            let full = link_prefix.is_none();
            results(definition, group, allowed, full, upper_bound, &mut tables);
        }
    }
    tables
}

/// experiments는 오래된 것부터. link_prefix가 없으면 report.md의 결과 요약이다.
pub fn summary(
    definition: &Definition,
    experiments: &[&Experiment],
    allowed: &BTreeSet<String>,
    link_prefix: Option<&str>,
) -> String {
    let protocol = &definition.protocol;
    let (trials, rounds) = (protocol.trials, protocol.rounds as usize);
    let need = (0..trials)
        .find(|&n| f64::from(n) / f64::from(trials) + 1e-9 >= protocol.min_pass_rate)
        .unwrap_or(trials);
    let rule = if need == trials {
        "한 번이라도 틀리면 실패입니다.".to_string()
    } else {
        format!("{trials}번 중 {need}번 이상 맞아야 통과입니다.")
    };
    let mut out = format!(
        "### 테스트 케이스\n\n케이스마다 {trials}번씩 실행해 출력을 정답과 비교했습니다. {rule}\n\n"
    );
    for case in &definition.cases {
        let error = if case.expect == Expect::Error { ": 에러가 나야 정상" } else { "" };
        let _ = writeln!(out, "- {}{error}", case.about);
    }
    out.push_str("\n### 통과한 방법\n\n");
    let passed: Vec<_> = definition.candidates.iter().filter(|c| allowed.contains(&c.id)).collect();
    passed.iter().for_each(|c| _ = writeln!(out, "- `{}`: {}", c.id, c.about));
    if passed.is_empty() {
        out.push_str("없습니다.\n");
    }

    let metrics = stats::paired_metrics(definition);
    let measured = !metrics.is_empty() || definition.lists("pass_rate");
    let mut upper_bound = false;
    let tables = environments(definition, experiments, allowed, link_prefix, &mut upper_bound);

    let mut notes: Vec<String> = Vec::new();
    if measured {
        let mut numbers = "표의 숫자는";
        if definition.lists("pass_rate") {
            notes.push("정답은 전체 실행 중 정답이 나온 횟수입니다.".into());
            numbers = "나머지 숫자는";
        }
        // 정답률만 측정하면 중앙값도, 부호 검정으로 정한 굵은 숫자도 없다.
        if !metrics.is_empty() {
            notes.push(match rounds {
                0 => format!("{numbers} 모든 방법이 정답을 맞힌 실행끼리만 비교한 중앙값입니다."),
                _ => format!(
                    "통과한 방법만 케이스마다 {rounds}번씩 번갈아 실행했고, {numbers} 중앙값입니다."
                ),
            });
            // 10번보다 적게 측정한 시간은 비교하지 않으므로 굵은 숫자를 설명하지 않는다.
            match rounds {
                0 => notes.push("굵은 숫자가 1위입니다. 우연이라고 보기 어려울 만큼 여러 번 앞섰을 때만 표시합니다(부호 검정 p < 0.01).".into()),
                10.. => notes.push(format!(
                    "굵은 숫자가 1위입니다. 다른 모든 방법보다 {rounds}번 중 {}번 이상 앞섰을 때만 표시합니다(부호 검정 p < 0.01).",
                    stats::wins_needed(rounds)
                )),
                _ => {}
            }
        }
        if metrics.contains(&"peak_memory") {
            notes.push("메모리는 가장 많이 쓴 프로세스 하나의 값이라서, 프로세스를 여러 개 띄우는 방법은 전체로 보면 이보다 더 씁니다.".into());
        }
    }
    if upper_bound {
        notes.push("'이하'라고 적힌 값은 그보다 작아서 정확히 재지 못한 것입니다.".into());
    }
    if link_prefix.is_some() {
        notes.push("실행한 명령과 도구 버전은 테스트 기록에 있습니다.".into());
    }
    let title = if measured { "측정 결과" } else { "테스트 환경" };
    let _ = write!(out, "\n### {title}\n\n");
    if !notes.is_empty() {
        let _ = write!(out, "{}\n\n", notes.join(" "));
    }
    out.push_str(&tables);

    let (mut failed, mut unavailable) = (Vec::new(), Vec::new());
    for c in definition.candidates.iter().filter(|c| !allowed.contains(&c.id)) {
        // 여러 테스트 기록의 이유를 모두 모은다. 한 번이라도 틀린 테스트 케이스는 빠지지 않는다.
        let entry = |status| {
            let mut lines = vec![format!("- `{}`: {}", c.id, c.about)];
            let mut found = false;
            for (_, record) in records(experiments, &c.id).filter(|(_, r)| r.status == status) {
                found = true;
                // 틀린 이유는 저장된 문장이 아니라 실행 기록에서 다시 만든다.
                let reasons = match status {
                    Status::Failed => judge::status(definition, record).1,
                    _ => record.reasons.clone(),
                };
                for reason in reasons {
                    let line = format!("  - {reason}");
                    if !lines.contains(&line) {
                        lines.push(line);
                    }
                }
            }
            found.then(|| lines.join("\n"))
        };
        if let Some(text) = entry(Status::Failed) {
            failed.push(text);
        } else if let Some(text) = entry(Status::Unavailable) {
            unavailable.push(text);
        }
    }
    for (title, list) in [("실패한 방법", failed), ("실행하지 못한 방법", unavailable)]
    {
        if !list.is_empty() {
            let _ = write!(out, "### {title}\n\n{}\n\n", list.join("\n"));
        }
    }
    out.trim_end().to_string()
}

pub fn summary_of_one(definition: &Definition, experiment: &Experiment) -> String {
    summary(definition, &[experiment], &passing(definition, &[experiment]), None)
}

fn table(out: &mut String, head: &[String], rows: &[Vec<String>]) {
    let line = |cells: &[String]| {
        let cells: Vec<String> = cells.iter().map(|c| c.replace('|', "\\|")).collect();
        format!("| {} |", cells.join(" | "))
    };
    let _ = writeln!(out, "{}\n|{}", line(head), " --- |".repeat(head.len()));
    rows.iter().for_each(|row| _ = writeln!(out, "{}", line(row)));
}

fn correctness(definition: &Definition, experiment: &Experiment, out: &mut String) {
    let env_floor = experiment.environment.memory_floor_bytes;
    let mut head = vec!["케이스".to_string()];
    head.extend(experiment.candidates.iter().map(|c| format!("`{}`", c.id)));
    let rows: Vec<Vec<String>> = definition
        .cases
        .iter()
        .map(|case| {
            let mut row = vec![case.short().to_string()];
            row.extend(experiment.candidates.iter().map(|candidate| {
                let trials: Vec<_> =
                    candidate.trials.iter().filter(|t| t.case == case.id).collect();
                if candidate.status == Status::Unavailable {
                    return "실행 못 함".into();
                }
                let passed = trials.iter().filter(|t| t.pass).count();
                let mut cell = format!("{}번 중 {passed}번", trials.len());
                // 시간 측정 회차가 없는 테스트(rounds = 0)는 맞게 답한 실행의 값을 정답률 옆에 적는다.
                if experiment.protocol.rounds == 0 {
                    for metric in stats::paired_metrics(definition) {
                        let values = stats::correct_trials(candidate, Some(&case.id), metric);
                        if !values.is_empty() {
                            let _ = write!(
                                cell,
                                " · {} {}",
                                label(metric),
                                amount(metric, stats::median(values.into_values()), env_floor)
                            );
                        }
                    }
                }
                if candidate.rounds.iter().any(|r| r.case == case.id && !r.correct) {
                    cell.push_str(" · 시간 측정 중 틀림");
                }
                cell
            }));
            row
        })
        .collect();
    out.push_str("\n## 케이스별 정답 횟수\n\n");
    table(out, &head, &rows);
}

fn timings(definition: &Definition, experiment: &Experiment, out: &mut String) {
    let metrics: Vec<&str> = TIMED_METRICS.into_iter().filter(|m| definition.lists(m)).collect();
    if metrics.is_empty() {
        return;
    }
    let labels: Vec<String> = metrics.iter().map(|m| label(m)).collect();
    for case in definition.cases.iter().filter(|c| c.timed) {
        let mut head = vec!["방법".to_string()];
        head.extend(labels.iter().cloned());
        let rows: Vec<Vec<String>> = experiment
            .candidates
            .iter()
            .filter(|c| c.status == Status::Passed)
            .map(|c| {
                let mut row = vec![format!("`{}`", c.id)];
                row.extend(metrics.iter().map(|metric| {
                    let values = stats::rounds(c, &case.id, metric);
                    let low = values.values().copied().fold(f64::INFINITY, f64::min);
                    let high = values.values().copied().fold(0.0, f64::max);
                    let middle = stats::median(values.values().copied());
                    let show = |v| amount(metric, v, experiment.environment.memory_floor_bytes);
                    format!("{} ({} ~ {})", show(middle), show(low), show(high))
                }));
                row
            })
            .collect();
        let _ = write!(
            out,
            "\n## {}: {}\n\n{}번씩 번갈아 실행한 중앙값입니다. 괄호 안은 최솟값과 최댓값입니다.\n\n",
            labels.join(", "),
            case.short(),
            experiment.protocol.rounds
        );
        table(out, &head, &rows);
    }
}

/// 방법이 보고한 값. rounds = 0이면 맞게 답한 실행의 것만 쓴다.
fn counted(c: &CandidateRecord, correct_only: bool) -> Vec<&BTreeMap<String, serde_json::Value>> {
    let trials = c.trials.iter().filter(|t| !correct_only || t.pass);
    trials.filter_map(|t| t.reported.as_ref()).collect()
}

fn reported(experiment: &Experiment, out: &mut String) {
    let correct_only = experiment.protocol.rounds == 0;
    let keys: BTreeSet<String> = experiment
        .candidates
        .iter()
        .flat_map(|c| counted(c, correct_only).into_iter().flat_map(|r| r.keys().cloned()))
        .collect();
    if keys.is_empty() {
        return;
    }
    let mut head = vec!["방법".to_string()];
    head.extend(keys.iter().map(|k| if k == "cost_usd" { label(k) } else { k.clone() }));
    let rows: Vec<Vec<String>> = experiment
        .candidates
        .iter()
        .map(|c| {
            let mut row = vec![format!("`{}`", c.id)];
            row.extend(keys.iter().map(|key| {
                let values: Vec<_> =
                    counted(c, correct_only).iter().filter_map(|r| r.get(key)).collect();
                let numbers: Vec<f64> = values.iter().filter_map(|v| v.as_f64()).collect();
                if values.is_empty() {
                    "-".into()
                } else if numbers.len() == values.len() {
                    match key.as_str() {
                        "cost_usd" => amount(key, stats::median(numbers), 0),
                        _ => number(stats::median(numbers)),
                    }
                } else {
                    let texts: BTreeSet<String> = values.iter().map(|v| v.to_string()).collect();
                    texts.into_iter().collect::<Vec<_>>().join(", ")
                }
            }));
            row
        })
        .collect();
    let which = if experiment.protocol.rounds == 0 { "정답을 맞힌" } else { "모든" };
    let _ = write!(out, "\n## 방법이 직접 기록한 값\n\n{which} 실행의 중앙값입니다.\n\n");
    table(out, &head, &rows);
}

pub fn report(definition: &Definition, experiment: &Experiment) -> String {
    let e = experiment;
    let env = &e.environment;
    let commit = match &e.git_commit {
        Some(c) if e.committed_before_run => format!("{c} (테스트 정의를 커밋한 뒤에 실행)"),
        Some(c) => format!("{c} (테스트 정의를 커밋하지 않고 실행)"),
        None => "git 없음".into(),
    };
    let mut out = format!(
        "# {}\n\n이 저장소의 테스트 도구 `efg`가 자동으로 만든 보고서입니다. 테스트에 쓴 파일은 이 폴더의 `definition/`에, 정답은 `expected/`에, 방법마다 나온 출력은 `raw/`에 있습니다.\n\n- 테스트 이름: {}\n- 실행한 시각: {} ~ {}\n- 커밋: {commit}\n",
        definition.title, e.evaluation_id, e.started_at, e.ended_at
    );
    let _ = writeln!(
        out,
        "- 환경: {} · {} · {}코어 · 메모리 {}",
        environment(e),
        env.arch,
        env.cores,
        memory(env.memory_bytes as f64)
    );
    let _ = writeln!(
        out,
        "- bash: {}\n- 시작할 때 시스템 부하(1분 load average): {}",
        env.bash_version, env.load_average_1m
    );
    env.env.iter().for_each(|(k, v)| _ = writeln!(out, "- 환경 변수: `{k}={v}`"));
    env.pass_env
        .iter()
        .for_each(|k| _ = writeln!(out, "- 넘겨준 환경 변수(저장된 출력에서 값을 가림): `{k}`"));
    out.push_str("- 저장된 출력에서 홈 폴더 경로는 `~`로 가렸습니다. 정답에 들어 있는 값은 가리지 않습니다.\n");
    let _ = write!(out, "\n## 결과 요약\n\n{}\n", summary_of_one(definition, e));
    if let Some(p) = &definition.problem {
        let _ = write!(out, "\n## 문제\n\n{}\n\n", p.description);
        let _ = writeln!(out, "- 통과: {}\n- 실패: {}", p.success, p.failure);
    }
    out.push_str("\n## 무엇을 왜 측정했나\n\n");
    for m in &definition.metrics {
        let _ = writeln!(out, "- {}: {}", label(&m.name), m.why);
    }
    correctness(definition, e, &mut out);
    timings(definition, e, &mut out);
    reported(e, &mut out);

    let data = &definition.dataset;
    let _ = write!(
        out,
        "\n## 테스트 데이터\n\n- 이름: {}\n- 구성: {}\n- 만든 방법: {}\n- 사용 권리: {}\n- sha256: {}\n\n",
        data.id, data.traits, data.source, data.rights, e.dataset.sha256
    );
    let rows: Vec<Vec<String>> = e
        .dataset
        .cases
        .iter()
        .map(|c| {
            let case = definition.cases.iter().find(|d| d.id == c.case);
            let name = case.map_or(c.case.as_str(), |d| d.short()).to_string();
            let [files, bytes] = [c.files as f64, c.bytes as f64].map(number);
            vec![name, files, bytes, c.input_sha256.clone()]
        })
        .collect();
    table(&mut out, &["케이스", "파일 수", "크기(바이트)", "입력 sha256"].map(String::from), &rows);
    out.push_str("\n## 실행한 명령과 도구 버전\n");
    for c in &e.candidates {
        let _ = write!(out, "\n### `{}`\n\n", c.id);
        c.tools.iter().for_each(|t| _ = writeln!(out, "- {}: {}", t.name, t.version));
        let _ = write!(out, "\n```bash\n{}\n```\n", c.command.trim_end());
    }
    out.push_str("\n## 한계\n\n");
    if definition.limitations.is_empty() {
        out.push_str("적어 둔 한계가 없습니다.\n");
    }
    definition.limitations.iter().for_each(|l| _ = writeln!(out, "- {l}"));
    let checkout = e
        .git_commit
        .as_ref()
        .filter(|_| e.committed_before_run)
        .map_or(String::new(), |c| format!("git checkout {c}\n"));
    let _ =
        write!(out, "\n## 다시 실행하기\n\n```bash\n{checkout}efg run {}\n```\n", e.evaluation_id);
    out.push_str("\n## 기록이 바뀌지 않았는지 확인하기\n\n이 폴더에서 실행합니다.\n\n```bash\nshasum -a 256 -c SHA256SUMS\n```\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_at_the_runner_floor_is_only_an_upper_bound() {
        assert_eq!(amount("peak_memory", 3_145_728.0, 3_145_728), "3.0MB 이하");
        assert_eq!(amount("peak_memory", 9_437_184.0, 3_145_728), "9.0MB");
        assert_eq!(memory(34_359_738_368.0), "32GB");
        assert_eq!(memory(1_610_612_736.0), "1.5GB");
        assert_eq!(
            (number(999.0), number(1_000.0), number(1_234_567.0), number(67_457.5)),
            ("999".into(), "1,000".into(), "1,234,567".into(), "67,458".into())
        );
    }
}
