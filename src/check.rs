//! `efg check`: 테스트 기록을 다시 채점하고 글과 맞춘다.

use crate::def::{self, Definition};
use crate::files;
use crate::guide;
use crate::judge;
use crate::record::*;
use crate::report;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

pub struct Problems(pub Vec<String>);

impl Problems {
    pub fn add(&mut self, path: &str, line: usize, message: impl std::fmt::Display) {
        self.0.push(format!("{path}:{line}: {message}"));
    }
}

pub fn check(root: &Path, fix: bool) -> Result<bool, String> {
    let mut problems = Problems(Vec::new());
    let evidence = load_evidence(root, &mut problems)?;
    check_history(root, &mut problems);
    // 테스트 기록을 믿을 수 없으면 검증 단계를 매기지도, 글을 새로 쓰지도 않는다.
    let sound = problems.0.is_empty();
    guide::check(root, &evidence, sound, fix, &mut problems)?;
    if problems.0.is_empty() {
        println!("문제 없음");
    } else {
        problems.0.iter().for_each(|p| println!("{p}"));
        if !sound {
            println!(
                "evidence/의 파일은 고칠 수 없습니다. 실수로 바꿨다면 git restore evidence/ 로 되돌리세요."
            );
        }
        println!("문제 {}개", problems.0.len());
    }
    Ok(problems.0.is_empty())
}

fn load_evidence(root: &Path, problems: &mut Problems) -> Result<Vec<Experiment>, String> {
    let dir = root.join("evidence");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| files::text_error(&dir, e))? {
        let entry = entry.map_err(|e| files::text_error(&dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if entry.path().is_dir() && !entry.path().is_symlink() {
            names.push(name);
        } else {
            problems.add(&format!("evidence/{name}"), 1, "테스트 기록 폴더가 아닙니다");
        }
    }
    names.sort();
    let mut loaded = Vec::new();
    for name in names {
        let place = format!("evidence/{name}");
        match verify(&dir.join(&name), &name) {
            Ok((experiment, found)) => {
                found.iter().for_each(|m| problems.add(&place, 1, m));
                loaded.push(experiment);
            }
            Err(message) => problems.add(&place, 1, message),
        }
    }
    Ok(loaded)
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| files::text_error(path, e))
}

/// 테스트 기록 폴더 하나. 읽을 수 없으면 Err, 읽었지만 맞지 않으면 문제 목록.
fn verify(dir: &Path, name: &str) -> Result<(Experiment, Vec<String>), String> {
    let mut found = Vec::new();
    let present = files::list_evidence(dir)?;
    let sums = read(&dir.join("SHA256SUMS"))?;
    let manifest = files::manifest(dir, &present)?;
    let by_file = |sums: &str| -> BTreeMap<String, String> {
        let lines = sums.lines().map(|l| l.split_once("  ").unwrap_or((l, l)));
        lines.map(|(hash, file)| (file.to_string(), hash.to_string())).collect()
    };
    let (recorded, actual) = (by_file(&sums), by_file(&manifest));
    for file in recorded.keys().chain(actual.keys()).collect::<BTreeSet<_>>() {
        let what = match (recorded.get(file), actual.get(file)) {
            (before, now) if before == now => continue,
            (_, None) => "파일이 없어졌습니다",
            (None, _) => "SHA256SUMS에 없는 파일입니다",
            _ => "파일이 바뀌었습니다",
        };
        found.push(format!("{file}: {what}"));
    }
    // 한 파일이 두 줄로 적혀 있으면 위에서는 마지막 줄만 본다.
    if found.is_empty() && sums != manifest {
        found.push("SHA256SUMS가 efg가 쓴 것과 다릅니다".into());
    }

    let experiment: Experiment = serde_json::from_str(&read(&dir.join("result.json"))?)
        .map_err(|e| format!("result.json을 읽지 못했습니다: {e}"))?;
    let definition = def::parse(&read(&dir.join("definition/eval.toml"))?)?;
    if files::tree_hash(&dir.join("definition"))? != experiment.definition_sha256 {
        found.push("definition/의 내용이 result.json에 적힌 해시와 다릅니다".into());
    }
    let e = &experiment;
    if e.experiment_id != name
        || !name
            .strip_prefix(&e.evaluation_id)
            .is_some_and(|rest| rest.len() == 17 && rest.starts_with('-'))
    {
        found.push("폴더 이름이 result.json의 experiment_id, evaluation_id와 다릅니다".into());
    }
    if e.protocol != definition.protocol
        || e.metrics != definition.metrics
        || !e.dataset.sha256.eq_ignore_ascii_case(&definition.dataset.sha256)
    {
        found.push("result.json의 protocol, metrics, dataset이 테스트 정의와 다릅니다".into());
    }
    rejudge(dir, &definition, &experiment, &present, &mut found)?;
    if experiment.efg_version == env!("CARGO_PKG_VERSION")
        && read(&dir.join("report.md"))? != report::report(&definition, &experiment)
    {
        found.push("report.md가 result.json으로 다시 만든 내용과 다릅니다".into());
    }
    Ok((experiment, found))
}

fn rejudge(
    dir: &Path,
    definition: &Definition,
    experiment: &Experiment,
    present: &[String],
    found: &mut Vec<String>,
) -> Result<(), String> {
    let ids: Vec<&str> = experiment.candidates.iter().map(|c| c.id.as_str()).collect();
    if ids != definition.candidates.iter().map(|c| c.id.as_str()).collect::<Vec<_>>() {
        found.push("방법 목록이 테스트 정의와 다릅니다".into());
    }
    let mut raws = BTreeSet::new();
    for candidate in &experiment.candidates {
        let id = &candidate.id;
        if definition.candidates.iter().any(|c| c.id == *id && c.run != candidate.command) {
            found.push(format!("{id}: 기록된 명령이 테스트 정의와 다릅니다"));
        }
        if candidate.status == Status::Unavailable {
            if !candidate.trials.is_empty() || !candidate.rounds.is_empty() {
                found.push(format!("{id}: 실행하지 못한 방법인데 실행 기록이 있습니다"));
            }
            continue;
        }
        // 실행을 하나 빼면 통과처럼 보인다. 케이스마다 정해진 횟수가 다 있어야 한다.
        let mut wanted: BTreeSet<(&str, u32)> = definition
            .cases
            .iter()
            .flat_map(|c| (1..=definition.protocol.trials).map(move |t| (c.id.as_str(), t)))
            .collect();
        let complete = candidate.trials.iter().all(|t| wanted.remove(&(t.case.as_str(), t.trial)));
        if !complete || !wanted.is_empty() {
            found.push(format!("{id}: 실행 기록의 케이스나 횟수가 테스트 정의와 다릅니다"));
        }
        for t in &candidate.trials {
            let run = t.trial.to_string();
            let (out, err) =
                (raw_path(id, &t.case, &run, "out"), raw_path(id, &t.case, &run, "err"));
            let what = format!("{id} {} 실행 {run}", t.case);
            if t.stdout != out
                || t.stderr != err
                || !present.contains(&out)
                || !present.contains(&err)
            {
                found.push(format!("{what}: 저장된 출력 파일이 없거나 경로가 다릅니다"));
                continue;
            }
            raws.extend([out.clone(), err]);
            let verdict = verdict(dir, definition, &t.case, &out, t.exit_code, t.timed_out)?;
            if (verdict.pass, verdict.expected, verdict.missing, verdict.extra)
                != (t.pass, t.expected, t.missing, t.extra)
            {
                found.push(format!("{what}: 다시 채점한 결과가 기록과 다릅니다"));
            }
        }
        let mut seen = BTreeSet::new();
        for r in &candidate.rounds {
            let run = format!("round{}", r.round);
            let (out, err) =
                (raw_path(id, &r.case, &run, "out"), raw_path(id, &r.case, &run, "err"));
            let what = format!("{id} {} 시간 측정 {}", r.case, r.round);
            let timed = definition.cases.iter().any(|c| c.id == r.case && c.timed);
            if !timed
                || r.round > definition.protocol.rounds
                || !seen.insert((r.case.as_str(), r.round))
            {
                found.push(format!("{what}: 테스트 정의에 없는 측정입니다"));
            }
            if r.correct {
                if present.contains(&out) {
                    found.push(format!("{what}: 맞았다고 적혀 있는데 틀린 출력이 남아 있습니다"));
                }
            } else if !present.contains(&out) {
                found.push(format!("{what}: 틀렸다고 적혀 있는데 출력 파일이 없습니다"));
            } else {
                raws.extend([out.clone(), err]);
                if verdict(dir, definition, &r.case, &out, r.exit_code, r.timed_out)?.pass {
                    found.push(format!("{what}: 다시 채점하면 정답인데 틀렸다고 적혀 있습니다"));
                }
            }
        }
        let (status, reasons) = judge::status(definition, candidate);
        if status != candidate.status
            || (experiment.efg_version == env!("CARGO_PKG_VERSION") && reasons != candidate.reasons)
        {
            found.push(format!("{id}: 통과 여부를 다시 계산한 결과가 기록과 다릅니다"));
        }
        let timed_cases = definition.cases.iter().filter(|c| c.timed).count();
        if status == Status::Passed
            && seen.len() != timed_cases * (definition.protocol.rounds as usize + 1)
        {
            found.push(format!("{id}: 시간 측정 횟수가 모자랍니다"));
        }
    }
    for file in present.iter().filter(|f| f.starts_with("raw/") && !raws.contains(*f)) {
        found.push(format!("{file}: result.json에 없는 출력 파일입니다"));
    }
    Ok(())
}

fn verdict(
    dir: &Path,
    definition: &Definition,
    case: &str,
    out: &str,
    exit_code: i32,
    timed_out: bool,
) -> Result<judge::Verdict, String> {
    let case = definition
        .cases
        .iter()
        .find(|c| c.id == case)
        .ok_or_else(|| format!("테스트 정의에 없는 케이스: {case}"))?;
    let answer = match case.expect {
        def::Expect::Error => Vec::new(),
        def::Expect::Match => {
            let path = dir.join(format!("expected/{}.txt", case.id));
            fs::read(&path).map_err(|e| files::text_error(&path, e))?
        }
    };
    judge::judge(case, &answer, &dir.join(out), exit_code, timed_out)
}

fn check_history(root: &Path, problems: &mut Problems) {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["-c", "core.quotePath=false"])
            .args(args)
            .output()
            .ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    // -m: 병합 커밋 안에서 바꾼 것도 본다.
    let log = git(&[
        "log",
        "-m",
        "--full-history",
        "--no-renames",
        "--diff-filter=MDT",
        "--name-status",
        "--format=",
        "--",
        "evidence",
    ]);
    let status =
        git(&["status", "--porcelain", "--no-renames", "--untracked-files=all", "--", "evidence"]);
    let (Some(log), Some(status)) = (log, status) else {
        println!("git 저장소가 아니거나 git을 실행할 수 없어서, 커밋 기록은 확인하지 못했습니다.");
        return;
    };
    if git(&["rev-parse", "--is-shallow-repository"]).is_some_and(|s| s.trim() == "true") {
        println!(
            "일부 기록만 받은 저장소(shallow clone)라서 git 기록을 전부 확인하지는 못했습니다. git fetch --unshallow를 실행하면 전부 확인합니다."
        );
    }
    for path in
        log.lines().filter_map(|l| l.split_once('\t').map(|(_, p)| p)).collect::<BTreeSet<_>>()
    {
        problems.add(path, 1, "커밋한 테스트 기록을 고치거나 지운 커밋이 있습니다");
    }
    for line in status.lines().filter(|l| !l.starts_with("??") && !l.starts_with("A ")) {
        problems.add(
            line.get(3..).unwrap_or(line),
            1,
            "커밋한 테스트 기록이 작업 폴더에서 바뀌었습니다",
        );
    }
}
