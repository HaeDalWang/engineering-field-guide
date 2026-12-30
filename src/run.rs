//! `efg run`: 정의를 복사해 데이터를 만들고, 방법을 실행하고, 테스트 기록을 남긴다.

use crate::def::{self, Candidate, Case, Definition, Expect};
use crate::exec::{self, Outcome};
use crate::files::{self, text_error};
use crate::judge;
use crate::record::*;
use crate::report;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type Reported = Option<BTreeMap<String, serde_json::Value>>;

const SETUP_TIMEOUT: Duration = Duration::from_secs(600);

/// 지워지는 것이 보장되는 폴더.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Session {
    definition: Definition,
    work: PathBuf,
    /// 방법마다 새로 만드는 작업 폴더에 복사할 정의 파일 (eval.toml, expected.txt 제외)
    visible: Vec<String>,
    expected: BTreeMap<String, Vec<u8>>,
    inputs: Vec<CaseInput>,
    /// 만들고 있는 기록 폴더
    record: PathBuf,
    /// 기록에서 지울 값과 대신 적을 말
    secrets: Vec<(String, String)>,
    runs: AtomicUsize,
}

pub fn run(root: &Path, id: &str) -> Result<(), String> {
    let source = root.join("evals").join(id);
    let text = fs::read_to_string(source.join("eval.toml"))
        .map_err(|e| text_error(&source.join("eval.toml"), e))?;
    def::parse(&text)?;
    let started_at = utc_now()?;
    let experiment_id = format!("{id}-{}", started_at.replace(['-', ':'], ""));
    let destination = root.join("evidence").join(&experiment_id);
    if destination.exists() {
        return Err(format!(
            "{experiment_id} 기록이 이미 있습니다. 이름에 초 단위 시각이 들어가므로 1초 뒤에 다시 실행하세요."
        ));
    }
    exec::catch_signals();

    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let temp = TempDir(std::env::temp_dir().join(format!("efg-{}-{nanos}", std::process::id())));
    fs::create_dir_all(&temp.0).map_err(|e| text_error(&temp.0, e))?;
    let work = fs::canonicalize(&temp.0).map_err(|e| text_error(&temp.0, e))?;
    let snapshot = work.join("snapshot");
    let (all, links) = files::list_definition(&source)?;
    files::copy(&source, &snapshot, &all)?;
    let definition_sha256 = files::tree_hash(&snapshot)?;
    // 복사본을 다시 읽는다. 검사한 내용과 기록하는 내용이 같아야 한다.
    let definition = def::parse(
        &fs::read_to_string(snapshot.join("eval.toml")).map_err(|e| text_error(&snapshot, e))?,
    )?;
    let (git_commit, committed_before_run) = git_state(root, &source, &links);
    let mut environment = environment(&definition)?;

    // 정답이 든 파일은 작업 폴더에 남기지 않는다. 테스트 기록을 쓸 때 메모리에서 되살린다.
    let mut answers = BTreeMap::new();
    for file in all.iter().filter(|f| is_answer(f)) {
        answers.insert(
            file.clone(),
            fs::read(snapshot.join(file)).map_err(|e| text_error(&snapshot, e))?,
        );
    }
    let visible = all.iter().filter(|f| *f != "eval.toml" && !is_answer(f)).cloned().collect();
    let mut secrets: Vec<(String, String)> = definition
        .protocol
        .pass_env
        .iter()
        .filter_map(|name| Some((std::env::var(name).ok()?, format!("<{name}>"))))
        .collect();
    secrets.extend(std::env::var("HOME").ok().map(|home| (home, "~".into())));
    secrets.retain(|(value, _)| value.len() >= 4);
    let mut session = Session {
        definition,
        work,
        visible,
        expected: BTreeMap::new(),
        inputs: Vec::new(),
        record: root.join("evidence").join(format!(".{experiment_id}.tmp")),
        secrets,
        runs: AtomicUsize::new(0),
    };

    session.prepare_data()?;
    for file in answers.keys() {
        fs::remove_file(snapshot.join(file)).map_err(|e| text_error(&snapshot, e))?;
    }
    let mut candidates = session.tool_versions()?;
    if candidates.iter().all(|c| c.status == Status::Unavailable) {
        let reasons: Vec<String> =
            candidates.iter().map(|c| format!("{}: {}", c.id, c.reasons.join(" "))).collect();
        return Err(format!("실행할 수 있는 방법이 없습니다.\n{}", reasons.join("\n")));
    }
    // 끝까지 가지 못하면 이 폴더는 지워진다.
    let evidence = root.join("evidence");
    fs::create_dir_all(&evidence).map_err(|e| text_error(&evidence, e))?;
    fs::create_dir(&session.record).map_err(|e| text_error(&session.record, e))?;
    let _record = TempDir(session.record.clone());
    session.trials(&mut candidates)?;
    session.rounds(&mut candidates)?;
    session.verify_inputs("방법 중 하나")?;
    environment.memory_floor_bytes = runner_peak_memory();
    for candidate in candidates.iter_mut().filter(|c| c.status != Status::Unavailable) {
        (candidate.status, candidate.reasons) = judge::status(&session.definition, candidate);
    }

    let d = &session.definition;
    let experiment = Experiment {
        schema_version: 1,
        experiment_id: experiment_id.clone(),
        evaluation_id: id.into(),
        started_at,
        ended_at: utc_now()?,
        efg_version: env!("CARGO_PKG_VERSION").into(),
        definition_sha256,
        git_commit,
        committed_before_run,
        environment,
        dataset: DatasetRecord {
            id: d.dataset.id.clone(),
            sha256: d.dataset.sha256.to_lowercase(),
            cases: std::mem::take(&mut session.inputs),
        },
        protocol: d.protocol.clone(),
        metrics: d.metrics.clone(),
        candidates,
    };
    session.write_evidence(&experiment, &answers, &destination)?;
    println!(
        "{}\n테스트 기록: {}",
        report::summary_of_one(&session.definition, &experiment),
        destination.display()
    );
    Ok(())
}

fn is_answer(file: &str) -> bool {
    file == "expected.txt" || file.ends_with("/expected.txt")
}

impl Session {
    /// 정의 파일만 있는 새 작업 폴더.
    fn fresh_dir(&self, files: &[String]) -> Result<TempDir, String> {
        let n = self.runs.fetch_add(1, Ordering::SeqCst);
        let dir = TempDir(self.work.join(format!("run/{n}")));
        files::copy(&self.work.join("snapshot"), &dir.0, files)?;
        Ok(dir)
    }

    fn env(&self, cwd: &Path, more: &[(&str, String)]) -> Vec<(String, String)> {
        let cwd = cwd.display().to_string();
        let mut env: Vec<(String, String)> = vec![
            ("PATH".into(), std::env::var("PATH").unwrap_or_default()),
            ("HOME".into(), cwd.clone()),
            ("TMPDIR".into(), cwd),
            ("LC_ALL".into(), "C".into()),
            ("TZ".into(), "UTC".into()),
        ];
        env.extend(self.definition.env.iter().map(|(k, v)| (k.clone(), v.clone())));
        env.extend(
            self.definition
                .protocol
                .pass_env
                .iter()
                .filter_map(|n| Some((n.clone(), std::env::var(n).ok()?))),
        );
        env.extend(more.iter().map(|(k, v)| (k.to_string(), v.clone())));
        env
    }

    /// generate, prepare, 버전 명령. 출력은 돌려주고 파일은 남기지 않는다.
    fn setup(
        &self,
        command: &str,
        files: &[String],
        more: &[(&str, String)],
    ) -> Result<(Outcome, String, String), String> {
        let dir = self.fresh_dir(files)?;
        let (out, err) = (self.work.join("setup.out"), self.work.join("setup.err"));
        let outcome =
            exec::run(command, &dir.0, &self.env(&dir.0, more), &out, &err, SETUP_TIMEOUT)?;
        let read = |p: &Path| {
            fs::read(p)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .map_err(|e| text_error(p, e))
        };
        let texts = (read(&out)?, read(&err)?);
        let _ = fs::remove_file(&out);
        let _ = fs::remove_file(&err);
        Ok((outcome, texts.0, texts.1))
    }

    fn prepare_data(&mut self) -> Result<(), String> {
        let data = self.work.join("data");
        fs::create_dir_all(&data).map_err(|e| text_error(&data, e))?;
        let out = [("OUT", data.display().to_string())];
        let mut all = self.visible.clone();
        all.extend(files::list(&self.work.join("snapshot"))?.into_iter().filter(|f| is_answer(f)));
        self.setup_step("dataset.generate", &self.definition.dataset.generate, &all, &out)?;
        let actual = files::tree_hash(&data)?;
        let declared = self.definition.dataset.sha256.to_lowercase();
        if actual != declared {
            return Err(format!(
                "테스트 데이터의 해시가 eval.toml과 다릅니다.\n  eval.toml에 적힌 값: {declared}\n  지금 만든 데이터:    {actual}\n일부러 바꿨으면 eval.toml의 dataset.sha256을 새 값으로 고치세요."
            ));
        }
        for case in &self.definition.cases {
            let dir = data.join(&case.id);
            if !dir.join("input").is_dir() {
                return Err(format!(
                    "테스트 데이터에 {}/input/ 폴더가 없습니다. 데이터를 만드는 명령(dataset.generate)을 확인하세요.",
                    case.id
                ));
            }
            if case.expect == Expect::Match {
                let path = dir.join("expected.txt");
                let answer = fs::read(&path).map_err(|_| {
                    format!("테스트 데이터에 {}/expected.txt 파일이 없습니다. 데이터를 만드는 명령(dataset.generate)을 확인하세요.", case.id)
                })?;
                self.expected.insert(case.id.clone(), answer);
            }
        }
        for file in files::list(&data)?.iter().filter(|f| is_answer(f)) {
            fs::remove_file(data.join(file)).map_err(|e| text_error(&data, e))?;
        }
        if let Some(prepare) = &self.definition.dataset.prepare {
            self.setup_step("dataset.prepare", prepare, &self.visible, &out)?;
        }
        for case in &self.definition.cases {
            let input = self.input(&case.id);
            let list = files::list(&input)?;
            let bytes =
                list.iter().map(|f| fs::metadata(input.join(f)).map_or(0, |m| m.len())).sum();
            self.inputs.push(CaseInput {
                case: case.id.clone(),
                input_sha256: files::tree_hash(&input)?,
                files: list.len(),
                bytes,
            });
        }
        Ok(())
    }

    fn setup_step(
        &self,
        name: &str,
        command: &str,
        files: &[String],
        env: &[(&str, String)],
    ) -> Result<(), String> {
        eprintln!("{name} 실행 중");
        let (outcome, _, stderr) = self.setup(command, files, env)?;
        if outcome.timed_out || outcome.exit_code != 0 {
            return Err(format!(
                "{name} 실패 (exit code {}):\n{}",
                outcome.exit_code,
                stderr.trim()
            ));
        }
        Ok(())
    }

    fn input(&self, case: &str) -> PathBuf {
        self.work.join("data").join(case).join("input")
    }

    fn tool_versions(&self) -> Result<Vec<CandidateRecord>, String> {
        let mut records = Vec::new();
        for candidate in &self.definition.candidates {
            let (mut tools, mut reasons) = (Vec::new(), Vec::new());
            for (name, command) in &candidate.tools {
                let (outcome, stdout, stderr) = self.setup(command, &self.visible, &[])?;
                let first = stdout.lines().chain(stderr.lines()).find(|l| !l.trim().is_empty());
                match first {
                    Some(line) if outcome.exit_code == 0 && !outcome.timed_out => {
                        tools.push(Tool {
                            name: name.clone(),
                            command: command.clone(),
                            version: self.redact(line.trim()),
                        });
                    }
                    _ => reasons.push(format!(
                        "`{name}`의 버전을 확인하지 못했습니다. 설치되어 있는지 확인하세요."
                    )),
                }
            }
            let status = if reasons.is_empty() { Status::Passed } else { Status::Unavailable };
            records.push(CandidateRecord {
                id: candidate.id.clone(),
                tools,
                command: candidate.run.clone(),
                status,
                reasons,
                trials: Vec::new(),
                rounds: Vec::new(),
            });
        }
        Ok(records)
    }

    fn redact(&self, text: &str) -> String {
        self.secrets.iter().fold(text.to_string(), |text, (value, name)| text.replace(value, name))
    }

    // 채점 전에 지운다. 그래야 check가 저장된 파일을 다시 채점해도 같은 결과가 나온다.
    fn redact_file(&self, path: &Path, answer: &[u8]) -> Result<(), String> {
        let mut body = fs::read(path).map_err(|e| text_error(path, e))?;
        let mut changed = false;
        for (value, name) in &self.secrets {
            let find = |text: &[u8]| text.windows(value.len()).position(|w| w == value.as_bytes());
            // 정답 안에 있는 값은 지우지 않는다. 지우면 맞는 답이 틀린 답이 된다.
            if find(answer).is_some() {
                continue;
            }
            let mut from = 0;
            while let Some(at) = find(&body[from..]).map(|i| from + i) {
                body.splice(at..at + value.len(), name.bytes());
                from = at + name.len();
                changed = true;
            }
        }
        if changed {
            fs::write(path, body).map_err(|e| text_error(path, e))?;
        }
        Ok(())
    }

    /// 방법을 케이스 하나에 한 번 실행하고 채점한다. run_name은 실행 번호 또는 round<k>.
    fn execute(
        &self,
        candidate: &Candidate,
        case: &Case,
        run_name: &str,
    ) -> Result<(Outcome, judge::Verdict, Reported), String> {
        let dir = self.fresh_dir(&self.visible)?;
        let metrics = dir.0.join("metrics.json");
        // 실행되는 동안은 작업 폴더에 쓴다. 컨테이너의 마운트한 폴더는 느려서 시간이 달라진다.
        let out = dir.0.with_extension("out");
        let err = dir.0.with_extension("err");
        let env = self.env(
            &dir.0,
            &[
                ("INPUT", self.input(&case.id).display().to_string()),
                ("METRICS", metrics.display().to_string()),
            ],
        );
        let outcome = exec::run(
            &candidate.run,
            &dir.0,
            &env,
            &out,
            &err,
            Duration::from_secs(self.definition.protocol.timeout_seconds),
        )?;
        let answer = self.expected.get(&case.id).map_or(&[][..], Vec::as_slice);
        self.redact_file(&out, answer)?;
        self.redact_file(&err, b"")?;
        let verdict = judge::judge(case, answer, &out, outcome.exit_code, outcome.timed_out)?;
        // 끝난 실행의 출력은 작업 폴더에 남기지 않는다(다음 방법이 읽거나 고친다). 맞은 시간 측정 회차의 출력은 버린다.
        let keep = !run_name.starts_with("round") || !verdict.pass;
        for (file, stream) in [(&out, "out"), (&err, "err")] {
            if keep {
                let target = self.record.join(raw_path(&candidate.id, &case.id, run_name, stream));
                let parent = target.parent().unwrap_or(&self.record);
                fs::create_dir_all(parent)
                    .and_then(|()| fs::copy(file, &target))
                    .map_err(|e| text_error(&target, e))?;
            }
            fs::remove_file(file).map_err(|e| text_error(file, e))?;
        }
        Ok((outcome, verdict, self.reported(&metrics)))
    }

    fn reported(&self, path: &Path) -> Reported {
        // 일반 파일이 아니면(FIFO 등) 읽다가 멈출 수 있다.
        let meta = fs::symlink_metadata(path).ok()?;
        if !meta.is_file() || meta.len() > 1 << 20 {
            return None;
        }
        let text = self.redact(&fs::read_to_string(path).ok()?);
        let map: BTreeMap<String, serde_json::Value> = serde_json::from_str(&text).ok()?;
        map.values().all(|v| v.is_number() || v.is_string()).then_some(map)
    }

    fn verify_input(&self, case: &str, who: &str) -> Result<(), String> {
        let before = self.inputs.iter().find(|i| i.case == case).map(|i| i.input_sha256.as_str());
        if files::tree_hash(&self.input(case)).ok().as_deref() != before {
            return Err(format!(
                "{who}이(가) 케이스 `{case}`의 입력 파일을 바꿨습니다. 다른 방법도 같은 입력을 써야 하므로 테스트를 멈춥니다. 입력 파일을 바꾸지 않게 명령을 고치세요."
            ));
        }
        Ok(())
    }

    fn verify_inputs(&self, who: &str) -> Result<(), String> {
        self.definition.cases.iter().try_for_each(|c| self.verify_input(&c.id, who))
    }

    fn trials(&self, records: &mut [CandidateRecord]) -> Result<(), String> {
        let d = &self.definition;
        let available: Vec<usize> =
            (0..records.len()).filter(|&i| records[i].status != Status::Unavailable).collect();
        let mut jobs = Vec::new();
        for trial in 1..=d.protocol.trials {
            for case in &d.cases {
                let first = jobs.len() / available.len();
                jobs.extend(
                    (0..available.len())
                        .map(|k| (trial, case, available[(first + k) % available.len()])),
                );
            }
        }
        let parallel = d.protocol.jobs > 1;
        let next = AtomicUsize::new(0);
        let stop = AtomicBool::new(false);
        let done: Mutex<Vec<(usize, Result<Trial, String>)>> = Mutex::new(Vec::new());
        let worker = || {
            loop {
                let n = next.fetch_add(1, Ordering::SeqCst);
                if n >= jobs.len() || stop.load(Ordering::SeqCst) {
                    return;
                }
                let (trial, case, index) = jobs[n];
                let candidate = &d.candidates[index];
                eprintln!("실행 {trial}/{} · {} · {}", d.protocol.trials, case.id, candidate.id);
                let result = self.execute(candidate, case, &trial.to_string()).and_then(
                    |(o, v, reported)| {
                        if !parallel {
                            self.verify_input(&case.id, &format!("방법 `{}`", candidate.id))?;
                        }
                        Ok(Trial {
                            case: case.id.clone(),
                            trial,
                            pass: v.pass,
                            exit_code: o.exit_code,
                            timed_out: o.timed_out,
                            wall_ms: o.wall_ms,
                            cpu_ms: o.cpu_ms,
                            peak_memory_bytes: o.peak_memory_bytes,
                            expected: v.expected,
                            missing: v.missing,
                            extra: v.extra,
                            reported,
                            stdout: raw_path(&candidate.id, &case.id, &trial.to_string(), "out"),
                            stderr: raw_path(&candidate.id, &case.id, &trial.to_string(), "err"),
                        })
                    },
                );
                stop.fetch_or(result.is_err(), Ordering::SeqCst);
                done.lock().expect("작업 스레드가 죽었습니다").push((n, result));
            }
        };
        std::thread::scope(|scope| {
            for _ in 0..d.protocol.jobs {
                scope.spawn(worker);
            }
        });
        let mut done = done.into_inner().map_err(|e| e.to_string())?;
        done.sort_by_key(|(n, _)| *n);
        let done = done.into_iter().map(|(n, result)| Ok((jobs[n].2, result?)));
        let done = done.collect::<Result<Vec<_>, String>>()?;
        let ran: Vec<&str> = available.iter().map(|&i| d.candidates[i].id.as_str()).collect();
        self.verify_inputs(&format!("방법 {} 중 하나", ran.join(", ")))?;
        for (index, trial) in done {
            records[index].trials.push(trial);
        }
        Ok(())
    }

    fn rounds(&self, records: &mut [CandidateRecord]) -> Result<(), String> {
        let d = &self.definition;
        let mut running: Vec<usize> = (0..records.len())
            .filter(|&i| {
                records[i].status != Status::Unavailable
                    && judge::status(d, &records[i]).0 == Status::Passed
            })
            .collect();
        for case in d.cases.iter().filter(|c| c.timed) {
            for round in 0..=d.protocol.rounds {
                if running.is_empty() {
                    return Ok(());
                }
                let mut order = running.clone();
                order.rotate_left(round as usize % running.len());
                for index in order {
                    let candidate = &d.candidates[index];
                    eprintln!(
                        "시간 측정 {round}/{} · {} · {}",
                        d.protocol.rounds, case.id, candidate.id
                    );
                    let name = format!("round{round}");
                    let (o, v, _) = self.execute(candidate, case, &name)?;
                    self.verify_input(&case.id, &format!("방법 `{}`", candidate.id))?;
                    records[index].rounds.push(Round {
                        case: case.id.clone(),
                        round,
                        correct: v.pass,
                        exit_code: o.exit_code,
                        timed_out: o.timed_out,
                        wall_ms: o.wall_ms,
                        cpu_ms: o.cpu_ms,
                        peak_memory_bytes: o.peak_memory_bytes,
                    });
                    if !v.pass {
                        running.retain(|&i| i != index);
                    }
                }
            }
        }
        Ok(())
    }

    fn write_evidence(
        &self,
        experiment: &Experiment,
        answers: &BTreeMap<String, Vec<u8>>,
        destination: &Path,
    ) -> Result<(), String> {
        let write = |name: &str, body: &[u8]| {
            let path = self.record.join(name);
            fs::create_dir_all(path.parent().unwrap_or(&self.record))
                .and_then(|()| fs::write(&path, body))
                .map_err(|e| text_error(&path, e))
        };
        let definition = self.record.join("definition");
        files::copy(
            &self.work.join("snapshot"),
            &definition,
            &files::list(&self.work.join("snapshot"))?,
        )?;
        for (file, body) in answers {
            write(&format!("definition/{file}"), body)?;
        }
        if files::tree_hash(&definition)? != experiment.definition_sha256 {
            return Err("실행 중에 테스트 정의가 바뀌었습니다. 결과를 저장하지 않습니다.".into());
        }
        for case in &self.definition.cases {
            if let Some(answer) = self.expected.get(&case.id) {
                write(&format!("expected/{}.txt", case.id), answer)?;
            }
        }
        let json = serde_json::to_string_pretty(experiment).map_err(|e| e.to_string())?;
        write("result.json", format!("{json}\n").as_bytes())?;
        write("report.md", report::report(&self.definition, experiment).as_bytes())?;
        let sums = files::manifest(&self.record, &files::list_evidence(&self.record)?)?;
        write("SHA256SUMS", sums.as_bytes())?;
        if exec::interrupted() {
            return Err("중단됐습니다.".into());
        }
        if destination.exists() {
            return Err("같은 이름의 기록이 이미 있습니다. 덮어쓰지 않습니다.".into());
        }
        fs::rename(&self.record, destination).map_err(|e| text_error(destination, e))
    }
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).env("LC_ALL", "C").output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

fn utc_now() -> Result<String, String> {
    output("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .ok_or_else(|| "date -u 를 실행하지 못했습니다.".into())
}

fn git_state(root: &Path, source: &Path, links: &[PathBuf]) -> (Option<String>, bool) {
    let root = root.display().to_string();
    let git = |args: &[&str]| output("git", &[&["-C", &root], args].concat());
    let commit = git(&["rev-parse", "HEAD"]);
    let paths: Vec<String> = std::iter::once(source)
        .chain(links.iter().map(PathBuf::as_path))
        .map(|p| p.display().to_string())
        .collect();
    let mut args = vec!["status", "--porcelain", "--untracked-files=all", "--ignored", "--"];
    args.extend(paths.iter().map(String::as_str));
    let manifest = source.join("eval.toml").display().to_string();
    // 무시 규칙에 걸린 파일도 커밋되지 않은 것이다. 해시에서 빼는 두 가지만 넘어간다.
    let clean = git(&args)
        .is_some_and(|s| s.lines().all(|l| l.ends_with(".DS_Store") || l.contains("__pycache__")));
    let tracked = git(&["ls-files", "--", &manifest]).is_some_and(|s| !s.is_empty());
    let committed = commit.is_some() && clean && tracked;
    (commit, committed)
}

/// 지금까지 efg가 쓴 최대 메모리. 방법을 모두 실행한 뒤에 읽어야 모든 실행의 최솟값으로 쓸 수 있다.
fn runner_peak_memory() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|l| l.strip_prefix("VmHWM:"));
    line.and_then(|l| l.split_whitespace().next()?.parse::<u64>().ok()).map_or(0, |kib| kib * 1024)
}

fn environment(definition: &Definition) -> Result<Environment, String> {
    let file = |path: &str| fs::read_to_string(path).unwrap_or_default();
    let field = |text: &str, key: &str| {
        let line = text.lines().find(|l| l.starts_with(key))?;
        Some(
            line[key.len()..]
                .trim_start_matches([' ', '\t', ':', '='])
                .trim_matches('"')
                .to_string(),
        )
    };
    let sysctl = |name: &str| output("sysctl", &["-n", name]);
    let (os_name, os_version, cpu, memory) = if cfg!(target_os = "macos") {
        let memory = sysctl("hw.memsize").and_then(|s| s.parse().ok());
        (
            output("sw_vers", &["-productName"]),
            output("sw_vers", &["-productVersion"]),
            sysctl("machdep.cpu.brand_string"),
            memory,
        )
    } else {
        let os = file("/etc/os-release");
        let kib = field(&file("/proc/meminfo"), "MemTotal")
            .and_then(|s| s.split(' ').next()?.parse::<u64>().ok());
        (
            field(&os, "NAME="),
            field(&os, "VERSION_ID="),
            field(&file("/proc/cpuinfo"), "model name"),
            kib.map(|k| k * 1024),
        )
    };
    let mut load = [0.0f64; 3];
    unsafe { libc::getloadavg(load.as_mut_ptr(), 3) };
    let home = std::env::var("HOME").ok().filter(|h| h.len() >= 4);
    let bash = output("bash", &["--version"]).ok_or("bash가 없습니다.")?;
    let unknown = || "알 수 없음".to_string();
    Ok(Environment {
        os_name: os_name.unwrap_or_else(unknown),
        os_version: os_version.unwrap_or_else(unknown),
        arch: std::env::consts::ARCH.into(),
        cpu: cpu.unwrap_or_else(unknown),
        cores: std::thread::available_parallelism().map_or(0, |n| n.get()),
        memory_bytes: memory.unwrap_or(0),
        memory_floor_bytes: 0,
        container: Path::new("/.dockerenv").exists(),
        bash_version: bash.lines().next().unwrap_or_default().into(),
        load_average_1m: (load[0] * 100.0).round() / 100.0,
        env: definition
            .env
            .iter()
            .map(|(k, v)| (k.clone(), home.as_ref().map_or(v.clone(), |h| v.replace(h, "~"))))
            .collect(),
        pass_env: definition.protocol.pass_env.clone(),
    })
}
