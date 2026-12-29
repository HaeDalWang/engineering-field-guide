//! 사람이 읽는 글: 근거 블록의 요약과 report.md.

use crate::def::Definition;
use crate::record::{CandidateRecord, Experiment, Status, Trial};
use crate::stats::{self, TIMED_METRICS, Verdict};
use std::collections::BTreeSet;
use std::fmt::Write;

/// 주어진 실험 모두에서 통과한 후보. 쓸 수 있었던 실험이 하나는 있어야 한다.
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
    format!("{:.1}MB", bytes / 1_048_576.0)
}

fn amount(metric: &str, value: f64, floor: u64) -> String {
    match metric {
        "peak_memory" if value <= floor as f64 => format!("{} 이하", memory(value)),
        "peak_memory" => memory(value),
        "pass_rate" => format!("{:.0}%", value * 100.0),
        "wall" | "cpu" => time(value),
        _ if value.fract() == 0.0 => format!("{value:.0}"),
        _ => format!("{value:.3}"),
    }
}

fn label(metric: &str) -> String {
    match metric {
        "wall" => "시간".into(),
        "cpu" => "CPU 시간".into(),
        "peak_memory" => "메모리".into(),
        "pass_rate" => "통과율".into(),
        reported => format!("`{reported}`"),
    }
}

/// below는 통과 기준에 못 미쳤지만 맞은 시행끼리는 견주는 후보다.
fn sentence(metric: &str, verdict: &Verdict, below: &BTreeSet<&str>, floor: u64) -> Option<String> {
    let name =
        |id: &str| format!("`{id}`{}", if below.contains(id) { "(통과 기준 미달)" } else { "" });
    let text = match verdict {
        Verdict::Nobody => return None,
        Verdict::Single(id) => {
            format!("견줄 수 있는 방법이 {} 하나뿐이라 순위를 매기지 않는다.", name(id))
        }
        Verdict::Winner { id, value, next, next_value, wins, samples } => {
            let (first, second) =
                (amount(metric, *value, floor), amount(metric, *next_value, floor));
            let record = if wins == samples {
                format!("{samples}판을 모두 이겼다.")
            } else {
                format!("{samples}판 중 {wins}판을 이겼다.")
            };
            let (head, tail) = match metric {
                "wall" => ("가장 빠른 방법", record),
                "pass_rate" => {
                    ("가장 자주 통과한 방법", "우연으로 보기 어려운 차이다(p < 0.05).".into())
                }
                "cpu" | "peak_memory" => ("가장 적게 쓴 방법", record),
                _ => ("값이 가장 낮은 방법", record),
            };
            format!("{head}은 {}({first}), 다음은 {}({second}). {tail}", name(id), name(next))
        }
        Verdict::TooFew => "10번보다 적게 재서 비교하지 않는다.".into(),
        Verdict::TooShort => "너무 짧아 비교하지 않음(중앙값 20ms 미만).".into(),
        Verdict::Unclear { best, value, rivals } => {
            let rivals: Vec<String> = rivals.iter().map(|r| name(r)).collect();
            format!(
                "뚜렷한 1등이 없다. 값이 가장 앞선 {}({})도 {}보다 낫다고 확인하지 못했다.",
                name(best),
                amount(metric, *value, floor),
                rivals.join(", ")
            )
        }
    };
    Some(format!("{}: {text}", label(metric)))
}

/// 같은 환경의 실험들에서 한 항목의 문장. 실험마다 1등이 다르면 아무도 대지 않는다.
fn agreed(
    metric: &str,
    group: &[&Experiment],
    below: &BTreeSet<&str>,
    verdict: impl Fn(&Experiment) -> Verdict,
) -> Option<String> {
    let last = group.last()?;
    let newest = verdict(last);
    if group.iter().any(|e| verdict(e).winner() != newest.winner()) {
        return Some(format!(
            "{}: 같은 환경의 실험 {}건에서 결과가 서로 달라 1등을 정하지 않는다.",
            label(metric),
            group.len()
        ));
    }
    sentence(metric, &newest, below, last.environment.memory_floor_bytes)
}

fn bullets(out: &mut String, title: &str, lines: &[String]) {
    if !lines.is_empty() {
        let _ = writeln!(out, "- {title}");
        lines.iter().for_each(|line| _ = writeln!(out, "  - {line}"));
    }
}

/// experiments는 오래된 것부터. link_prefix가 있으면 실험 기록 링크를 단다.
pub fn summary(
    definition: &Definition,
    experiments: &[&Experiment],
    allowed: &BTreeSet<String>,
    link_prefix: Option<&str>,
) -> String {
    let mut groups: Vec<(String, Vec<&Experiment>)> = Vec::new();
    for &e in experiments.iter().rev() {
        let key = environment(e);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, group)) => group.insert(0, e),
            None => groups.push((key, vec![e])),
        }
    }
    let mut out = String::new();
    let below: BTreeSet<&str> = definition
        .candidates
        .iter()
        .map(|c| c.id.as_str())
        .filter(|id| !allowed.contains(*id))
        .collect();
    for (env, group) in &groups {
        let Some(newest) = group.last() else { continue };
        let date = newest.started_at.get(..10).unwrap_or_default();
        let link = link_prefix.map_or(String::new(), |p| {
            format!(" · [실험 기록]({p}evidence/{}/report.md)", newest.experiment_id)
        });
        let _ = writeln!(out, "**{env}** · {date}{link}\n");
        let before = out.len();
        let metrics = stats::paired_metrics(definition);
        if definition.protocol.rounds == 0 {
            let lines: Vec<String> = metrics
                .iter()
                .filter_map(|m| agreed(m, group, &below, |e| stats::pooled(e, m)))
                .collect();
            bullets(&mut out, "맞게 답한 시행끼리 짝지어 견준 값(모든 케이스)", &lines);
        } else {
            for case in definition.cases.iter().filter(|c| c.timed) {
                let verdict =
                    |m| agreed(m, group, &below, |e| stats::timed(e, &case.id, m, allowed));
                bullets(
                    &mut out,
                    &case.about,
                    &metrics.iter().filter_map(|m| verdict(m)).collect::<Vec<_>>(),
                );
            }
        }
        if definition.lists("pass_rate")
            && let Some(line) = agreed("pass_rate", group, &below, |e| stats::pass_rate(e, allowed))
        {
            let _ = writeln!(out, "- {line}");
        }
        if out.len() > before {
            out.push('\n');
        }
    }

    let names: Vec<String> = definition
        .candidates
        .iter()
        .filter(|c| allowed.contains(&c.id))
        .map(|c| format!("`{}`", c.id))
        .collect();
    let names = if names.is_empty() { "없음".into() } else { names.join(", ") };
    let _ = writeln!(out, "맞게 답한 방법: {names}");
    let (mut failed, mut unavailable) = (Vec::new(), Vec::new());
    for c in definition.candidates.iter().filter(|c| !allowed.contains(&c.id)) {
        let newest_with = |status| {
            records(experiments, &c.id)
                .filter(|(_, r)| r.status == status)
                .last()
                .map(|(_, r)| &r.reason)
        };
        if let Some(reason) = newest_with(Status::Failed) {
            failed.push(format!("- `{}`: {reason}", c.id));
        } else if let Some(reason) = newest_with(Status::Unavailable) {
            unavailable.push(format!("- `{}`: {reason}", c.id));
        }
    }
    for (title, list) in [("틀린 방법", failed), ("실행하지 못한 방법", unavailable)] {
        if !list.is_empty() {
            let _ = write!(out, "\n{title}:\n\n{}\n", list.join("\n"));
        }
    }
    out.trim_end().to_string()
}

pub fn summary_of_one(definition: &Definition, experiment: &Experiment) -> String {
    summary(definition, &[experiment], &passing(definition, &[experiment]), None)
}

fn table(out: &mut String, head: &[String], rows: &[Vec<String>]) {
    let _ = writeln!(out, "| {} |\n|{}", head.join(" | "), " --- |".repeat(head.len()));
    rows.iter().for_each(|row| _ = writeln!(out, "| {} |", row.join(" | ")));
}

fn correctness(definition: &Definition, experiment: &Experiment, out: &mut String) {
    let env_floor = experiment.environment.memory_floor_bytes;
    let mut head = vec!["후보".to_string()];
    head.extend(definition.cases.iter().map(|c| c.id.clone()));
    let rows: Vec<Vec<String>> = experiment
        .candidates
        .iter()
        .map(|candidate| {
            let mut row = vec![format!("`{}`", candidate.id)];
            row.extend(definition.cases.iter().map(|case| {
                let trials: Vec<_> =
                    candidate.trials.iter().filter(|t| t.case == case.id).collect();
                if candidate.status == Status::Unavailable {
                    return "실행 못 함".into();
                }
                let passed = trials.iter().filter(|t| t.pass).count();
                let mut cell = format!("{passed}/{} 통과", trials.len());
                // 시간 재는 판이 없는 평가(rounds = 0)는 맞게 답한 시행의 값을 통과율 옆에 적는다.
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
                    cell.push_str(" · 시간 재는 중 틀림");
                }
                cell
            }));
            row
        })
        .collect();
    out.push_str("\n## 정확도\n\n");
    table(out, &head, &rows);
}

fn timings(definition: &Definition, experiment: &Experiment, out: &mut String) {
    let metrics: Vec<&str> = TIMED_METRICS.into_iter().filter(|m| definition.lists(m)).collect();
    if metrics.is_empty() {
        return;
    }
    for case in definition.cases.iter().filter(|c| c.timed) {
        let mut head = vec!["후보".to_string()];
        head.extend(metrics.iter().map(|m| format!("{} 중앙값 (최소 ~ 최대)", label(m))));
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
                    format!(
                        "{} ({} ~ {})",
                        amount(metric, middle, experiment.environment.memory_floor_bytes),
                        amount(metric, low, experiment.environment.memory_floor_bytes),
                        amount(metric, high, experiment.environment.memory_floor_bytes)
                    )
                }));
                row
            })
            .collect();
        let _ = write!(
            out,
            "\n## 시간을 잰 결과: {}\n\n{}판, 판마다 한 번씩 번갈아 실행했다.\n\n",
            case.about, experiment.protocol.rounds
        );
        table(out, &head, &rows);
    }
}

fn reported(experiment: &Experiment, out: &mut String) {
    // rounds = 0이면 맞게 답한 시행의 값만 쓴다.
    let counted = |t: &&Trial| experiment.protocol.rounds > 0 || t.pass;
    let trials = || {
        experiment
            .candidates
            .iter()
            .flat_map(|c| &c.trials)
            .filter(counted)
            .filter_map(|t| t.reported.as_ref())
    };
    let keys: BTreeSet<&String> = trials().flat_map(|r| r.keys()).collect();
    if keys.is_empty() {
        return;
    }
    let mut head = vec!["후보".to_string()];
    head.extend(keys.iter().map(|k| k.to_string()));
    let rows: Vec<Vec<String>> = experiment
        .candidates
        .iter()
        .map(|c| {
            let mut row = vec![format!("`{}`", c.id)];
            row.extend(keys.iter().map(|key| {
                let values: Vec<_> = c
                    .trials
                    .iter()
                    .filter(counted)
                    .filter_map(|t| t.reported.as_ref()?.get(*key))
                    .collect();
                let numbers: Vec<f64> = values.iter().filter_map(|v| v.as_f64()).collect();
                if values.is_empty() {
                    "-".into()
                } else if numbers.len() == values.len() {
                    format!("{}", stats::median(numbers))
                } else {
                    let texts: BTreeSet<String> =
                        values.iter().map(|v| v.to_string().replace('|', "\\|")).collect();
                    texts.into_iter().collect::<Vec<_>>().join(", ")
                }
            }));
            row
        })
        .collect();
    let which = if experiment.protocol.rounds == 0 { "맞게 답한 시행" } else { "시행" };
    let _ = write!(out, "\n## 후보가 보고한 값 ({which}의 중앙값)\n\n");
    table(out, &head, &rows);
}

pub fn report(definition: &Definition, experiment: &Experiment) -> String {
    let e = experiment;
    let env = &e.environment;
    let commit = match &e.git_commit {
        Some(c) if e.committed_before_run => format!("{c} (실행 전에 커밋한 정의)"),
        Some(c) => format!("{c} (정의를 커밋하지 않고 실행했다)"),
        None => "git 없음".into(),
    };
    let mut out = format!(
        "# {}\n\n- 실험: {}\n- 시각: {} ~ {}\n- 커밋: {commit}\n",
        definition.title, e.experiment_id, e.started_at, e.ended_at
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
        "- bash: {}\n- 시작할 때 1분 평균 부하: {}",
        env.bash_version, env.load_average_1m
    );
    env.env.iter().for_each(|(k, v)| _ = writeln!(out, "- 환경 변수: `{k}={v}`"));
    env.pass_env
        .iter()
        .for_each(|k| _ = writeln!(out, "- 넘겨받은 환경 변수(값은 남기지 않음): `{k}`"));
    let _ = write!(out, "\n## 결과 요약\n\n{}\n", summary_of_one(definition, e));
    correctness(definition, e, &mut out);
    timings(definition, e, &mut out);
    reported(e, &mut out);

    let data = &definition.dataset;
    let _ = write!(
        out,
        "\n## 데이터\n\n- id: {}\n- sha256: {}\n- 특징: {}\n- 사용 권리: {}\n- 출처: {}\n\n",
        data.id, e.dataset.sha256, data.traits, data.rights, data.source
    );
    let rows: Vec<Vec<String>> = e
        .dataset
        .cases
        .iter()
        .map(|c| {
            vec![c.case.clone(), c.files.to_string(), c.bytes.to_string(), c.input_sha256.clone()]
        })
        .collect();
    table(&mut out, &["케이스", "파일 수", "바이트", "입력 해시"].map(String::from), &rows);
    out.push_str("\n## 도구와 명령\n");
    for c in &e.candidates {
        let _ = write!(out, "\n### `{}`\n\n", c.id);
        c.tools.iter().for_each(|t| _ = writeln!(out, "- {}: {}", t.name, t.version));
        let _ = write!(out, "\n```bash\n{}\n```\n", c.command.trim_end());
    }
    out.push_str("\n## 알려진 한계\n\n");
    if definition.limitations.is_empty() {
        out.push_str("적은 것이 없다.\n");
    }
    definition.limitations.iter().for_each(|l| _ = writeln!(out, "- {l}"));
    let checkout = e
        .git_commit
        .as_ref()
        .filter(|_| e.committed_before_run)
        .map_or(String::new(), |c| format!("git checkout {c}\n"));
    let _ =
        write!(out, "\n## 다시 해 보기\n\n```bash\n{checkout}efg run {}\n```\n", e.evaluation_id);
    out.push_str("\n## 검증 방법\n\n이 폴더에서 다음을 실행한다.\n\n```bash\nshasum -a 256 -c SHA256SUMS\n```\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_at_the_runner_floor_is_only_an_upper_bound() {
        assert_eq!(amount("peak_memory", 3_145_728.0, 3_145_728), "3.0MB 이하");
        assert_eq!(amount("peak_memory", 9_437_184.0, 3_145_728), "9.0MB");
    }
}
