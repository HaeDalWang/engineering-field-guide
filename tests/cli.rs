//! 버리는 git 저장소에 작은 테스트를 만들고 efg 실행 파일을 부른다.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Eval {
    problem: bool,
    limitations: bool,
    trials: u32,
    rounds: u32,
    protocol: &'static str,
    metrics: &'static [&'static str],
    /// (id, expect, timed, 입력, 정답)
    cases: Vec<(&'static str, &'static str, bool, &'static str, &'static str)>,
    candidates: Vec<(&'static str, &'static str)>,
}

impl Default for Eval {
    fn default() -> Self {
        Eval {
            problem: true,
            limitations: true,
            trials: 3,
            rounds: 0,
            protocol: "",
            metrics: &["correct"],
            cases: vec![("a", "match", false, "hello", "hello\n")],
            candidates: vec![("good", "cat \"$INPUT/f\"")],
        }
    }
}

/// 정답을 맞히되, 호출 순번 n에 따라 다르게 움직이는 방법을 만들 때 앞에 붙인다.
const COUNT: &str =
    "n=$(cat \"$STATE/n\" 2>/dev/null || echo 0); n=$((n+1)); echo $n >\"$STATE/n\"\n";

fn shell(dir: &Path, command: &str) -> String {
    let out = Command::new("bash").args(["-c", command]).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "{command}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

impl Repo {
    fn new() -> Repo {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "efg-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).unwrap();
        fs::create_dir_all(dir.join("evals")).unwrap();
        shell(
            &dir,
            "git init -q && git config user.email t@example.com && git config user.name t && echo state/ >.gitignore",
        );
        Repo(dir)
    }

    fn write(&self, path: &str, body: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).unwrap()
    }

    fn define(&self, eval: &Eval) {
        self.define_as("t", eval);
    }

    fn define_as(&self, name: &str, eval: &Eval) {
        let dir = self.0.join("evals").join(name);
        let _ = fs::remove_dir_all(&dir);
        for (id, expect, _, input, answer) in &eval.cases {
            self.write(&format!("evals/{name}/data/{id}/input/f"), &format!("{input}\n"));
            if *expect == "match" {
                self.write(&format!("evals/{name}/data/{id}/expected.txt"), answer);
            }
        }
        let hash = shell(
            &dir.join("data"),
            r"find . -type f | sed 's|^\./||' | LC_ALL=C sort | tr '\n' '\0' | xargs -0 shasum -a 256 | shasum -a 256",
        );
        let mut text = "title = \"t\"\n".to_string();
        if eval.limitations {
            text += "limitations = [\"작은 시험이다\"]\n";
        }
        if eval.problem {
            text += "[problem]\ndescription = \"d\"\nscenario = \"s\"\ngoal = \"g\"\nsuccess = \"s\"\nfailure = \"f\"\n";
        }
        text += &format!(
            "[dataset]\nid = \"d\"\nsource = \"s\"\nrights = \"r\"\ntraits = \"t\"\ngenerate = 'cp -R data/. \"$OUT\"'\nsha256 = \"{}\"\n",
            &hash[..64]
        );
        text += &format!(
            "[protocol]\ntrials = {}\nrounds = {}\n{}\n",
            eval.trials, eval.rounds, eval.protocol
        );
        text += &format!("[env]\nSTATE = \"{}\"\n", self.0.join("state").display());
        for name in eval.metrics {
            text += &format!("[[metrics]]\nname = \"{name}\"\nwhy = \"w\"\n");
        }
        for (id, expect, timed, _, _) in &eval.cases {
            text += &format!(
                "[[cases]]\nid = \"{id}\"\nabout = \"케이스 {id}\"\nexpect = \"{expect}\"\ntimed = {timed}\n"
            );
        }
        for (id, run) in &eval.candidates {
            text += &format!(
                "[[candidates]]\nid = \"{id}\"\nabout = \"a\"\ntools = {{ sh = \"echo 1\" }}\nrun = '''\n{run}\n'''\n"
            );
        }
        self.write(&format!("evals/{name}/eval.toml"), &text);
    }

    fn commit(&self) {
        shell(&self.0, "git add -A && git commit -qm x");
    }

    fn efg(&self, args: &[&str]) -> (i32, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_efg"))
            .args(args)
            .current_dir(&self.0)
            .env("HOST_ONLY", "host-only-value")
            .env("PASSED", "passed-secret-value")
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap();
        (out.status.code().unwrap(), text)
    }

    fn experiments(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.0.join("evidence")) else { return Vec::new() };
        let mut names: Vec<String> =
            entries.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    /// 테스트 실행이 성공해야 하고, 새 기록 폴더의 경로를 돌려준다.
    fn run(&self) -> String {
        self.run_as("t")
    }

    fn run_as(&self, name: &str) -> String {
        let before = self.experiments();
        if let Some(last) = before.last() {
            // id가 초 단위라 같은 초에 두 번 실행할 수 없다.
            std::thread::sleep(std::time::Duration::from_millis(1100));
            assert!(!last.ends_with(".tmp"));
        }
        let (code, text) = self.efg(&["run", name]);
        assert_eq!(code, 0, "{text}");
        format!(
            "evidence/{}",
            self.experiments().into_iter().find(|n| !before.contains(n)).unwrap()
        )
    }

    fn result(&self, experiment: &str) -> serde_json::Value {
        serde_json::from_str(&self.read(&format!("{experiment}/result.json"))).unwrap()
    }

    fn candidate(&self, experiment: &str, id: &str) -> serde_json::Value {
        self.result(experiment)["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()
            .clone()
    }

    fn page(&self, marker: &str, rest: &str) {
        self.write("guide/page.md", &format!("# 글\n\n{marker}\n<!-- /efg -->\n\n{rest}"));
    }

    fn fixed_level(&self) -> String {
        self.page("<!-- efg eval=t -->", "");
        let (code, text) = self.efg(&["check", "--fix"]);
        assert_eq!(code, 0, "{text}");
        let page = self.read("guide/page.md");
        let before = "[검증 단계](../README.md#검증-단계) ";
        let at = page.find(before).unwrap() + before.len();
        page[at..at + 2].to_string()
    }

    fn check_fails(&self, expected: &str) {
        let (code, text) = self.efg(&["check"]);
        assert_eq!(code, 1, "{text}");
        assert!(text.contains(expected), "\"{expected}\" 없음:\n{text}");
    }
}

fn with(candidates: Vec<(&'static str, &'static str)>) -> Eval {
    Eval { candidates, ..Eval::default() }
}

fn timed(rounds: u32, candidates: Vec<(&'static str, &'static str)>) -> Eval {
    Eval {
        rounds,
        trials: 1,
        metrics: &["wall"],
        cases: vec![("a", "match", true, "hello", "hello\n")],
        candidates,
        ..Eval::default()
    }
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

#[test]
fn wrong_answer_gets_no_timing() {
    let repo = Repo::new();
    repo.define(&timed(1, vec![("good", "cat \"$INPUT/f\""), ("bad", "echo no")]));
    let e = repo.run();
    assert_eq!(repo.candidate(&e, "bad")["status"], "failed");
    assert_eq!(repo.candidate(&e, "bad")["rounds"].as_array().unwrap().len(), 0);
    let report = repo.read(&format!("{e}/report.md"));
    let timing = report.split("## 시간: 케이스 a").nth(1).unwrap().split("\n## ").next().unwrap();
    assert!(timing.contains("`good`") && !timing.contains("`bad`"), "{timing}");
    // 10번보다 적게 측정한 시간에는 굵은 숫자를 설명하지 않는다.
    assert!(
        !report.contains("굵은 숫자")
            && report.contains("- 시간 (케이스 a): 비교할 방법이 하나뿐입니다."),
        "{report}"
    );
}

#[test]
fn wrong_answer_in_timed_round_disqualifies() {
    let repo = Repo::new();
    let flaky = leak(format!("{COUNT}[ $n -le 1 ] && cat \"$INPUT/f\" || echo no"));
    repo.define(&timed(2, vec![("flaky", flaky)]));
    let e = repo.run();
    assert_eq!(repo.candidate(&e, "flaky")["status"], "failed");
    assert!(repo.0.join(&e).join("raw/flaky/a.round0.out").exists());
    assert_eq!(repo.efg(&["check"]).0, 0);
}

#[test]
fn winner_needs_the_sign_test() {
    let repo = Repo::new();
    let fast = "sleep 0.05; cat \"$INPUT/f\"";
    let slow = "sleep 0.25; cat \"$INPUT/f\"";
    repo.define(&timed(10, vec![("fast", fast), ("slow", slow)]));
    let e = repo.run();
    let report = repo.read(&format!("{e}/report.md"));
    assert!(report.contains("- 시간 (케이스 a) 1위: `fast` (10번 중 10번 앞섬)"), "{report}");

    // 시간 측정 10회차 중 한 회차만 져도 1위가 아니다. 호출 1은 실행, 2는 예열이다.
    let spiky = leak(format!("{COUNT}[ $n -eq 7 ] && sleep 0.6 || sleep 0.05; cat \"$INPUT/f\""));
    repo.define(&timed(10, vec![("spiky", spiky), ("slow", slow)]));
    let e = repo.run();
    let report = repo.read(&format!("{e}/report.md"));
    assert!(report.contains("- 시간 (케이스 a): 뚜렷한 1위가 없습니다."), "{report}");
}

#[test]
fn reported_values_are_compared_over_correct_pairs() {
    let repo = Repo::new();
    let skill = "cat \"$INPUT/f\"; echo '{\"tokens\": 100, \"model\": \"m\"}' >\"$METRICS\"";
    // 틀린 답에 적은 값(1)이 섞이면 결과가 뒤집힌다.
    let bare = "if [ \"$(cat \"$INPUT/f\")\" = one ]; then cat \"$INPUT/f\"; echo '{\"tokens\": 200}' >\"$METRICS\"; else echo no; echo '{\"tokens\": 1}' >\"$METRICS\"; fi";
    repo.define(&Eval {
        trials: 10,
        metrics: &["tokens"],
        cases: vec![("a", "match", false, "one", "one\n"), ("b", "match", false, "two", "two\n")],
        candidates: vec![("skill", skill), ("bare", bare)],
        ..Eval::default()
    });
    repo.commit();
    let e = repo.run();
    assert_eq!(repo.candidate(&e, "bare")["status"], "failed");
    let report = repo.read(&format!("{e}/report.md"));
    assert!(
        report.contains("| `skill` | **100** |\n| `bare` (실패) | 200 |\n")
            && report.contains("- `tokens` 1위: `skill` (10번 중 10번 앞섬)"),
        "{report}"
    );
    assert!(
        report
            .contains("| 케이스 a | 10번 중 10번 · `tokens` 100 | 10번 중 10번 · `tokens` 200 |\n")
            && report.contains("| 케이스 b | 10번 중 10번 · `tokens` 100 | 10번 중 0번 |\n"),
        "{report}"
    );
    assert_eq!(repo.fixed_level(), "L3");
}

#[test]
fn changing_the_input_stops_the_run() {
    let repo = Repo::new();
    repo.define(&with(vec![("writer", "cat \"$INPUT/f\"; echo x >>\"$INPUT/f\"")]));
    let (code, text) = repo.efg(&["run", "t"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("`writer`") && text.contains("입력 파일을 바꿨습니다"), "{text}");
    assert!(repo.experiments().is_empty());
}

#[test]
fn dataset_hash_mismatch_stops_the_run() {
    let repo = Repo::new();
    repo.define(&Eval::default());
    repo.write("evals/t/data/a/input/f", "changed\n");
    let (code, text) = repo.efg(&["run", "t"]);
    assert_eq!(code, 2);
    assert!(text.contains("테스트 데이터의 해시가 eval.toml과 다릅니다"), "{text}");
    assert!(repo.experiments().is_empty());
}

#[test]
fn host_environment_is_hidden_and_pass_env_values_are_not_recorded() {
    let repo = Repo::new();
    let run = "echo \"$PASSED\" >&2; test -z \"${HOST_ONLY-}\" && cat \"$INPUT/f\"";
    repo.define(&Eval { protocol: "pass_env = [\"PASSED\"]", ..with(vec![("good", run)]) });
    let e = repo.run();
    assert_eq!(repo.candidate(&e, "good")["status"], "passed");
    assert_eq!(repo.result(&e)["environment"]["pass_env"][0], "PASSED");
    let found = Command::new("grep")
        .args(["-r", "passed-secret-value"])
        .arg(repo.0.join("evidence"))
        .status()
        .unwrap();
    assert_eq!(found.code(), Some(1));
}

#[test]
fn missing_tool_is_unavailable() {
    let repo = Repo::new();
    repo.define(&with(vec![("good", "cat \"$INPUT/f\""), ("other", "cat \"$INPUT/f\"")]));
    let text = repo.read("evals/t/eval.toml");
    let at = text.rfind("echo 1").unwrap();
    repo.write(
        "evals/t/eval.toml",
        &format!("{}no-such-tool-efg --version{}", &text[..at], &text[at + 6..]),
    );
    let e = repo.run();
    assert_eq!(repo.candidate(&e, "other")["status"], "unavailable");
    assert_eq!(repo.candidate(&e, "other")["trials"].as_array().unwrap().len(), 0);
    assert_eq!(repo.candidate(&e, "good")["status"], "passed");
}

#[test]
fn hung_candidate_is_killed_with_its_children() {
    let repo = Repo::new();
    let hang = "(sleep 2; touch \"$STATE/alive\") & sleep 30";
    repo.define(&Eval { trials: 1, protocol: "timeout_seconds = 1", ..with(vec![("hang", hang)]) });
    let e = repo.run();
    let trial = &repo.candidate(&e, "hang")["trials"][0];
    assert_eq!((trial["timed_out"].as_bool(), trial["pass"].as_bool()), (Some(true), Some(false)));
    std::thread::sleep(std::time::Duration::from_millis(2000));
    assert!(!repo.0.join("state/alive").exists());
}

#[test]
fn peak_memory_is_in_bytes() {
    let repo = Repo::new();
    repo.define(&Eval {
        trials: 1,
        ..with(vec![("big", "python3 -c 'x = b\"a\" * 100_000_000; print(\"hello\")'")])
    });
    let e = repo.run();
    let peak = repo.candidate(&e, "big")["trials"][0]["peak_memory_bytes"].as_u64().unwrap();
    assert!((100_000_000..200_000_000).contains(&peak), "{peak}");
}

#[test]
fn expected_answers_are_not_on_disk() {
    let repo = Repo::new();
    // 작업 폴더 전체(데이터, 정의 복사본, 방법 폴더)를 뒤진다.
    let look = "find \"$INPUT/../../..\" -name expected.txt | grep -c . || true";
    repo.define(&Eval {
        cases: vec![("a", "match", false, "x", "0\n")],
        ..with(vec![("look", look)])
    });
    let e = repo.run();
    assert_eq!(repo.candidate(&e, "look")["status"], "passed");
    assert_eq!(repo.read(&format!("{e}/definition/data/a/expected.txt")), "0\n");
}

#[test]
fn swallowed_error_fails_an_error_case() {
    let repo = Repo::new();
    repo.define(&Eval {
        cases: vec![("broken", "error", false, "x", "")],
        ..with(vec![("swallow", "false | cat"), ("strict", "set -o pipefail; false | cat")])
    });
    let e = repo.run();
    assert_eq!(repo.candidate(&e, "swallow")["status"], "failed");
    assert_eq!(repo.candidate(&e, "strict")["status"], "passed");
}

#[test]
fn validation_lists_every_problem() {
    let repo = Repo::new();
    repo.define(&Eval { trials: 0, rounds: 3, ..with(vec![("Bad_Id", "true"), ("two", " ")]) });
    let (code, text) = repo.efg(&["run", "t"]);
    assert_eq!(code, 2);
    for key in ["protocol.trials", "protocol.rounds", "candidates[0].id", "candidates[1].run"] {
        assert!(text.contains(key), "{key}:\n{text}");
    }
}

#[test]
fn snapshot_follows_symlinks_and_commit_state_covers_targets() {
    let repo = Repo::new();
    repo.define(&with(vec![("good", "cat \"$INPUT/f\"; test -f linked/tool.sh")]));
    repo.write("shared/tool.sh", "echo 1\n");
    std::os::unix::fs::symlink("../../shared", repo.0.join("evals/t/linked")).unwrap();
    repo.commit();
    let e = repo.run();
    assert_eq!(repo.result(&e)["committed_before_run"], true);
    assert!(!repo.0.join(&e).join("definition/linked").is_symlink());
    assert_eq!(repo.read(&format!("{e}/definition/linked/tool.sh")), "echo 1\n");
    repo.write("shared/tool.sh", "echo 2\n");
    let e = repo.run();
    assert_eq!(repo.result(&e)["committed_before_run"], false);
}

#[test]
fn check_finds_an_edited_raw_file() {
    let repo = Repo::new();
    repo.define(&Eval::default());
    let e = repo.run();
    assert_eq!(repo.efg(&["check"]).0, 0);
    let sums = repo.read(&format!("{e}/SHA256SUMS"));
    repo.write(&format!("{e}/SHA256SUMS"), &format!("{}  result.json\n{sums}", "0".repeat(64)));
    repo.check_fails("SHA256SUMS가 efg가 쓴 것과 다릅니다");
    repo.write(&format!("{e}/SHA256SUMS"), &sums);
    repo.write(&format!("{e}/raw/good/a.1.out"), "other\n");
    repo.check_fails("파일이 바뀌었습니다");
    repo.check_fails("git restore evidence/");
}

#[test]
fn a_finder_file_in_the_record_folder_is_not_evidence() {
    let repo = Repo::new();
    let touch =
        "cat \"$INPUT/f\"; for d in \"$STATE\"/../evidence/.*.tmp; do : >\"$d/.DS_Store\"; done";
    repo.define(&with(vec![("good", touch)]));
    let e = repo.run();
    assert!(repo.0.join(&e).join(".DS_Store").exists());
    assert_eq!(repo.efg(&["check"]).0, 0);
}

#[test]
fn check_finds_a_flipped_verdict_with_new_sums() {
    let repo = Repo::new();
    repo.define(&with(vec![("good", "cat \"$INPUT/f\""), ("bad", "echo no")]));
    let e = repo.run();
    let result =
        repo.read(&format!("{e}/result.json")).replace("\"pass\": false", "\"pass\": true");
    repo.write(&format!("{e}/result.json"), &result);
    shell(
        &repo.0.join(&e),
        "find . -type f ! -name SHA256SUMS | sed 's|^\\./||' | xargs shasum -a 256 >SHA256SUMS",
    );
    repo.check_fails("다시 채점한 결과가 기록과 다릅니다");
}

#[test]
fn check_finds_a_deleted_experiment() {
    let repo = Repo::new();
    repo.define(&Eval::default());
    let e = repo.run();
    repo.commit();
    assert_eq!(repo.efg(&["check"]).0, 0);
    fs::remove_dir_all(repo.0.join(&e)).unwrap();
    repo.check_fails("작업 폴더에서 바뀌었습니다");
    repo.commit();
    repo.check_fails("고치거나 지운 커밋이 있습니다");
}

#[test]
fn changed_definition_makes_evidence_stale() {
    let repo = Repo::new();
    repo.define(&Eval::default());
    repo.run();
    assert_eq!(repo.fixed_level(), "L2");
    repo.define(&with(vec![("good", "cat \"$INPUT/f\" ")]));
    let (_, text) = repo.efg(&["check"]);
    assert!(text.contains("예전 테스트 정의로 실행한 1건은 제외"), "{text}");
    assert_eq!(repo.fixed_level(), "L0");
}

/// 방법 둘을 10번씩 측정하는 테스트. 모든 조건을 갖추면 L3다.
fn comparable() -> Eval {
    Eval {
        trials: 3,
        ..timed(
            10,
            vec![
                ("good", "sleep 0.03; cat \"$INPUT/f\""),
                ("other", "sleep 0.03; cat \"$INPUT/f\""),
            ],
        )
    }
}

fn level_of(eval: Eval, commit: bool) -> String {
    let repo = Repo::new();
    repo.define(&eval);
    if commit {
        repo.commit();
    }
    repo.run();
    repo.fixed_level()
}

#[test]
fn level_three_needs_everything() {
    assert_eq!(level_of(comparable(), true), "L3");
    assert_eq!(level_of(comparable(), false), "L2");
    assert_eq!(level_of(Eval { limitations: false, ..comparable() }, true), "L2");
    // 20ms보다 짧으면 측정한 것으로 치지 않는다.
    let instant = timed(10, vec![("good", "cat \"$INPUT/f\""), ("other", "cat \"$INPUT/f\"")]);
    assert_eq!(level_of(Eval { trials: 3, ..instant }, true), "L2");
}

#[test]
fn level_two_needs_problem_and_three_trials() {
    assert_eq!(level_of(Eval { problem: false, ..Eval::default() }, true), "L1");
    assert_eq!(level_of(Eval { trials: 2, ..Eval::default() }, true), "L1");
    // 방법이 하나뿐이라 측정한 비교가 없다.
    assert_eq!(level_of(Eval::default(), true), "L2");
}

#[test]
fn a_candidate_that_failed_once_is_not_passing() {
    let repo = Repo::new();
    repo.define(&with(vec![
        ("good", "cat \"$INPUT/f\""),
        ("flaky", "test -f \"$STATE/break\" && echo no || cat \"$INPUT/f\""),
    ]));
    repo.run();
    repo.write("state/break", "");
    repo.run();
    repo.fixed_level();
    let page = repo.read("guide/page.md");
    assert!(
        page.contains("### 통과한 방법\n\n- `good`: a\n\n###")
            && page.contains("### 실패한 방법\n\n- `flaky`: a\n"),
        "{page}"
    );
}

#[test]
fn stale_block_is_reported_then_fixed() {
    let repo = Repo::new();
    repo.define(&Eval::default());
    repo.run();
    repo.page("<!-- efg eval=t -->", "");
    repo.check_fails("글의 테스트 결과가 테스트 기록과 다릅니다");
    // 글에만 문제가 있으면 evidence/를 되돌리라고 하지 않는다.
    assert!(!repo.efg(&["check"]).1.contains("git restore evidence/"));
    assert_eq!(repo.efg(&["check", "--fix"]).0, 0);
    assert_eq!(repo.efg(&["check"]).0, 0);
}

#[test]
fn code_blocks_and_claims_must_come_from_evidence() {
    let repo = Repo::new();
    repo.define(&with(vec![("good", "set -e\ncat \"$INPUT/f\""), ("bad", "echo no")]));
    repo.run();
    let page = |rest: &str| {
        repo.page("<!-- efg eval=t -->", rest);
        repo.efg(&["check", "--fix"])
    };
    let (code, text) =
        page("```bash\ncat \"$INPUT/f\"\n```\n\n```\nhello\n```\n\n`best` 는 코드다.\n");
    assert_eq!(code, 0, "{text}");
    let (code, text) = page("```bash\nrm -rf /tmp/x\n```\n");
    assert!(code == 1 && text.contains("테스트하지 않은 코드 블록"), "{text}");
    let (_, text) = page("```bash\ncat \"$INPUT\n```\n");
    assert!(text.contains("테스트하지 않은 코드 블록"), "줄 일부만 같은 것은 안 된다: {text}");
    // 줄 맨 앞이 아닌 곳의 코드 블록, 들여 쓴 코드, 더 깊이 들여 쓴 가짜 닫는 줄
    for moved in ["> ```\n> hello\n> ```\n", "- ```\n  hello\n  ```\n", "1. ~~~\n", "  ```\n"] {
        let (code, text) = page(moved);
        assert!(code == 1 && text.contains("줄 맨 앞에서 ```로 시작해야"), "{moved}: {text}");
    }
    for indented in ["\n    rm -rf x\n", "## 제목\n\trm -rf x\n"] {
        let (code, text) = page(indented);
        assert!(
            code == 1
                && text.contains("들여쓰기로 만든 코드 블록은 쓸 수 없습니다. ```로 감싸야 합니다"),
            "{indented}: {text}"
        );
    }
    let (_, text) = page("```\n    ```\nrm -rf x\n```\n");
    assert!(text.contains("테스트하지 않은 코드 블록"), "{text}");
    // 짝 없는 백틱 뒤의 글은 화면에 그대로 보인다.
    let (_, text) = page("` 이것이 가장 빠르다\n");
    assert!(text.contains("\"빠르\""), "{text}");
    let (_, text) = page("```bash\necho no\n```\n");
    assert!(
        text.contains("코드 블록에 테스트에서 실패한 명령이 들어 있습니다 (방법 `bad`)"),
        "{text}"
    );
    let (_, text) = page("이 방법이 가장 빠르다.\nThis is the Best way.\n");
    assert!(text.contains("\"빠르\"") && text.contains("\"best\""), "{text}");
    // 받침이 바뀐 말도 잡는다.
    for word in ["빠릅", "빠름", "빠를", "빨랐", "느립", "느림", "느릴", "느려", "느렸"]
    {
        let (_, text) = page(&format!("이 방법이 {word}\n"));
        assert!(text.contains(&format!("\"{word}\"")), "{word}: {text}");
    }
}

#[test]
fn page_rules() {
    let repo = Repo::new();
    repo.define(&Eval { problem: false, ..Eval::default() });
    repo.run();
    repo.write("guide/recipes/r.md", "# 글\n\n<!-- efg eval=t -->\n<!-- /efg -->\n\n## 문제\n");
    let (code, text) = repo.efg(&["check", "--fix"]);
    assert_eq!(code, 1);
    assert!(
        text.contains("L2 이상이어야 합니다")
            && text.contains("`## 이렇게 하면 틀립니다` 제목이 없습니다")
            && !text.contains("`## 문제` 제목"),
        "{text}"
    );
    fs::remove_file(repo.0.join("guide/recipes/r.md")).unwrap();

    repo.page("<!-- efg -->", "## 출처\n\n- https://example.com/best-practices\n");
    assert_eq!(repo.efg(&["check", "--fix"]).0, 0);
    repo.page("<!-- efg -->", "");
    repo.check_fails("`## 출처`");
    repo.page("<!-- efg eval=t -->", "<!-- efg -->\n<!-- /efg -->\n");
    repo.check_fails("정확히 하나");
}

#[test]
fn every_failed_case_is_listed() {
    let repo = Repo::new();
    repo.define(&Eval {
        cases: vec![("a", "match", false, "x", "x\n"), ("b", "error", false, "y", "")],
        ..with(vec![("bad", "echo no")])
    });
    repo.run();
    repo.fixed_level();
    let page = repo.read("guide/page.md");
    let expected = "### 실패한 방법\n\n- `bad`: a\n  - 케이스 a: 정답 1건 중 1건이 빠졌고 관계없는 1건이 섞였습니다 (exit code 0)\n  - 케이스 b: 에러가 나야 하는데 나지 않았습니다 (exit code 0)\n";
    assert!(page.contains(expected), "{page}");
}

#[test]
fn output_of_a_failed_candidate_proves_nothing() {
    let repo = Repo::new();
    repo.define(&with(vec![("good", "cat \"$INPUT/f\""), ("bad", "echo wrong-answer")]));
    repo.run();
    repo.page("<!-- efg eval=t -->", "```\nwrong-answer\n```\n");
    let (code, text) = repo.efg(&["check", "--fix"]);
    assert!(code == 1 && text.contains("테스트하지 않은 코드 블록"), "{text}");
}

#[test]
fn accuracy_line_shows_counts_and_whether_they_differ() {
    let repo = Repo::new();
    let run = |wrong_after: u32| {
        leak(format!("{COUNT}[ $n -gt {wrong_after} ] && echo no || cat \"$INPUT/f\""))
    };
    let eval = |wrong_after| Eval {
        trials: 15,
        metrics: &["pass_rate"],
        ..with(vec![("all", "cat \"$INPUT/f\""), ("some", run(wrong_after))])
    };
    repo.define(&eval(14));
    let report = repo.read(&format!("{}/report.md", repo.run()));
    assert!(
        report.contains("| `all` | 15번 중 15번 |\n| `some` (실패) | 15번 중 14번 |\n")
            && report.contains("- 정답: 차이가 우연일 수 있어서 1위를 표시하지 않았습니다."),
        "{report}"
    );
    assert!(
        report.contains("## 문제\n\nd\n\n- 통과: s\n- 실패: f\n")
            && report.contains("## 무엇을 왜 측정했나\n\n- 정답률: w\n"),
        "{report}"
    );
    // 정답률만 측정하면 중앙값과 부호 검정 이야기를 하지 않는다.
    assert!(
        report.contains("### 측정 결과\n\n정답은 전체 실행 중 정답이 나온 횟수입니다.\n\n"),
        "{report}"
    );
    repo.write("state/n", "0");
    repo.define(&eval(8));
    let report = repo.read(&format!("{}/report.md", repo.run()));
    assert!(
        report.contains("| `all` | **15번 중 15번** |\n| `some` (실패) | 15번 중 8번 |\n")
            && report.contains(
                "- 정답: 굵은 숫자는 우연이라고 보기 어려운 차이입니다(Fisher 검정 p < 0.05)."
            ),
        "{report}"
    );
}

#[test]
fn sentence_numbers_come_from_runs_every_method_answered() {
    let repo = Repo::new();
    let say = |tokens: &str| {
        format!("cat \"$INPUT/f\"; echo \"{{\\\"tokens\\\": {tokens}}}\" >\"$METRICS\"")
    };
    let a = leak(say("$([ \"$(cat \"$INPUT/f\")\" = cheap ] && echo 10 || echo 9000)"));
    let b = leak(format!(
        "if [ \"$(cat \"$INPUT/f\")\" = cheap ]; then {}; else echo no; fi",
        say("50")
    ));
    repo.define(&Eval {
        trials: 10,
        metrics: &["tokens"],
        cases: ["cheap", "dear", "costly"]
            .map(|id| (id, "match", false, id, leak(format!("{id}\n"))))
            .to_vec(),
        candidates: vec![("a", a), ("b", b)],
        ..Eval::default()
    });
    repo.commit();
    let report = repo.read(&format!("{}/report.md", repo.run()));
    let expected = "| `a` | **10** |\n| `b` (실패) | 50 |\n";
    assert!(
        report.contains(expected) && report.contains("- `tokens` 1위: `a` (10번 중 10번 앞섬)"),
        "{report}"
    );
    assert_eq!(repo.fixed_level(), "L3");
}

#[test]
fn the_whole_block_reads_as_written() {
    let repo = Repo::new();
    let say = |tokens: u32| {
        format!("cat \"$INPUT/f\"; echo '{{\"tokens\": {tokens}, \"cost\": 5}}' >\"$METRICS\"")
    };
    let bad = format!("{}; if [ \"$(cat \"$INPUT/f\")\" = two ]; then echo more; fi", say(300));
    repo.define(&Eval {
        trials: 10,
        metrics: &["tokens", "cost"],
        cases: vec![("a", "match", false, "one", "one\n"), ("b", "match", false, "two", "two\n")],
        candidates: vec![("good", leak(say(100))), ("other", leak(say(200))), ("bad", leak(bad))],
        ..Eval::default()
    });
    let text = repo.read("evals/t/eval.toml");
    repo.write("evals/t/eval.toml", &text.replace("\"케이스 b\"", "\"케이스 b (두 번째)\""));
    repo.commit();
    let e = repo.run();
    repo.fixed_level();

    let result = repo.result(&e);
    let env = &result["environment"];
    let text = |v: &serde_json::Value| v.as_str().unwrap().to_string();
    let cpu = if env["cpu"] == "알 수 없음" { text(&env["arch"]) } else { text(&env["cpu"]) };
    let container = if env["container"] == true { " · 컨테이너" } else { "" };
    let place = format!(
        "**{} {} · {cpu}{container}** · {} · [테스트 기록](../{e}/report.md)",
        text(&env["os_name"]),
        text(&env["os_version"]),
        &text(&result["started_at"])[..10],
    );
    let expected = r#"<!-- efg eval=t -->
**[검증 단계](../README.md#검증-단계) L3** (최고 L3): 결과를 보기 전에 통과 기준을 커밋했고, 모든 케이스가 통과했으며, 다른 방법과 같은 조건에서 10번 이상 실행해 비교했습니다.

### 테스트 케이스

케이스마다 10번씩 실행해 출력을 정답과 비교했습니다. 한 번이라도 틀리면 실패입니다.

- 케이스 a
- 케이스 b (두 번째)

### 통과한 방법

- `good`: a
- `other`: a

### 측정 결과

표의 숫자는 모든 방법이 정답을 맞힌 실행끼리만 비교한 중앙값입니다. 굵은 숫자가 1위입니다. 우연이라고 보기 어려울 만큼 여러 번 앞섰을 때만 표시합니다(부호 검정 p < 0.01). 실행한 명령과 도구 버전은 테스트 기록에 있습니다.

PLACE

| 방법 | `tokens` | `cost` |
| --- | --- | --- |
| `good` | **100** | 5 |
| `other` | 200 | 5 |
| `bad` (실패) | 300 | 5 |

- `cost`: 뚜렷한 1위가 없습니다.

### 실패한 방법

- `bad`: a
  - 케이스 b: 정답 1건은 모두 나왔지만 관계없는 1건이 섞였습니다 (exit code 0)
<!-- /efg -->"#
        .replace("PLACE", &place);
    let page = repo.read("guide/page.md");
    assert_eq!(page, format!("# 글\n\n{expected}\n\n"));
}

#[test]
fn a_failed_method_is_never_the_winner() {
    let repo = Repo::new();
    let say =
        |tokens: u32| format!("cat \"$INPUT/f\"; echo '{{\"tokens\": {tokens}}}' >\"$METRICS\"");
    let bad = format!("{}; if [ \"$(cat \"$INPUT/f\")\" = two ]; then echo more; fi", say(100));
    repo.define(&Eval {
        trials: 10,
        metrics: &["tokens"],
        cases: vec![("a", "match", false, "one", "one\n"), ("b", "match", false, "two", "two\n")],
        candidates: vec![("good", leak(say(200))), ("bad", leak(bad))],
        ..Eval::default()
    });
    let report = repo.read(&format!("{}/report.md", repo.run()));
    assert!(
        report.contains("| `good` | 200 |\n| `bad` (실패) | 100 |\n")
            && report.contains("- `tokens`: 실패한 방법이 가장 앞서서 1위를 표시하지 않았습니다.")
            && !report.contains("1위: "),
        "{report}"
    );
}

#[test]
fn a_failed_method_stays_in_the_table_when_answers_are_counted() {
    let repo = Repo::new();
    repo.define(&Eval {
        metrics: &["pass_rate", "wall"],
        ..timed(1, vec![("good", "cat \"$INPUT/f\""), ("bad", "echo no")])
    });
    let report = repo.read(&format!("{}/report.md", repo.run()));
    assert!(report.contains("| `bad` (실패) | 1번 중 0번 | - |\n"), "{report}");
    assert!(
        report.contains("정답은 전체 실행 중 정답이 나온 횟수입니다. 통과한 방법만 케이스마다 1번씩 번갈아 실행했고, 나머지 숫자는 중앙값입니다."),
        "{report}"
    );
}

#[test]
fn case_short_names_must_differ() {
    let repo = Repo::new();
    repo.define(&Eval {
        cases: vec![("a", "match", false, "x", "x\n"), ("b", "match", false, "y", "y\n")],
        ..Eval::default()
    });
    let text = repo.read("evals/t/eval.toml");
    let text =
        text.replace("\"케이스 a\"", "\"로그 (gzip)\"").replace("\"케이스 b\"", "\"로그 (json)\"");
    repo.write("evals/t/eval.toml", &text);
    let (code, text) = repo.efg(&["run", "t"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("cases[1].about: 괄호 앞 이름이 다른 케이스와 같습니다: \"로그\""),
        "{text}"
    );
}

#[test]
fn a_bar_does_not_split_a_table_cell() {
    let repo = Repo::new();
    let run = "cat \"$INPUT/f\"; echo '{\"model\": \"x|y\"}' >\"$METRICS\"";
    repo.define(&with(vec![("good", run)]));
    let text = repo.read("evals/t/eval.toml");
    repo.write("evals/t/eval.toml", &text.replace("\"케이스 a\"", "\"a | b\""));
    let report = repo.read(&format!("{}/report.md", repo.run()));
    assert!(
        report.contains("| a \\| b | 3번 중 3번 |\n")
            && report.contains("| `good` | \"x\\|y\" |\n"),
        "{report}"
    );
}

#[test]
fn no_answer_of_another_run_is_in_the_work_directory() {
    let repo = Repo::new();
    // 입력과 정답이 같은 글자다. 작업 폴더 전체에서 입력 파일 말고는 없어야 한다.
    let look = "found=$(grep -rl \"$(cat \"$INPUT/f\")\" \"$INPUT/../../..\" | grep -v '/input/f$')\n\
                [ -z \"$found\" ] && cat \"$INPUT/f\" || echo \"$found\"";
    repo.define(&Eval {
        rounds: 2,
        cases: vec![("a", "match", true, "xyzzy-answer", "xyzzy-answer\n")],
        ..with(vec![
            ("good", "cat \"$INPUT/f\""),
            ("look", look),
            ("bad", "cat \"$INPUT/f\"; echo more"),
        ])
    });
    let e = repo.run();
    assert_eq!(repo.candidate(&e, "look")["status"], "passed");
    assert!(repo.read(&format!("{e}/raw/good/a.1.out")).contains("xyzzy"));
}

/// 에이전트 테스트: 방법마다 시간, 금액, 틀리는 횟수를 state 파일로 정한다.
fn agent_eval() -> Eval {
    agent_eval_for("g")
}

/// 방법 id는 `without-이름`, `with-이름`이다.
fn agent_eval_for(name: &str) -> Eval {
    let script = |id: &str| {
        leak(format!(
            "n=$(cat \"$STATE/{id}.n\" 2>/dev/null || echo 0); n=$((n+1)); echo $n >\"$STATE/{id}.n\"\n\
             sleep $(cat \"$STATE/{id}.sleep\")\n\
             if [ $n -le $(cat \"$STATE/{id}.wrong\") ]; then echo wrong; else cat \"$INPUT/f\"; fi\n\
             echo \"{{\\\"cost_usd\\\": $(cat \"$STATE/{id}.cost\")}}\" >\"$METRICS\""
        ))
    };
    Eval {
        trials: 10,
        protocol: "min_pass_rate = 0.5",
        metrics: &["pass_rate", "wall", "cost_usd"],
        candidates: vec![
            (leak(format!("without-{name}")), script(&format!("without-{name}"))),
            (leak(format!("with-{name}")), script(&format!("with-{name}"))),
        ],
        ..Eval::default()
    }
}

/// (id, 대기 초, 금액, 틀리는 횟수)
fn behave(repo: &Repo, with: (&str, &str, u32), without: (&str, &str, u32)) {
    behave_for(repo, "g", with, without);
}

fn behave_for(repo: &Repo, name: &str, with: (&str, &str, u32), without: (&str, &str, u32)) {
    for (id, (sleep, cost, wrong)) in
        [(format!("with-{name}"), with), (format!("without-{name}"), without)]
    {
        for (ext, value) in
            [("sleep", sleep.to_string()), ("cost", cost.to_string()), ("wrong", wrong.to_string())]
        {
            repo.write(&format!("state/{id}.{ext}"), &value);
        }
        let _ = fs::remove_file(repo.0.join(format!("state/{id}.n")));
    }
}

const SAME: (&str, &str, u32) = ("0", "0.01", 0);

/// guide/skills/s.md가 소개하는 스킬 s를 테스트 정의에 연결한다.
fn define_skill(repo: &Repo, id: &str, eval: &Eval) {
    repo.define_as(id, eval);
    repo.write("skills/s/SKILL.md", "스킬");
    std::os::unix::fs::symlink("../../skills/s", repo.0.join(format!("evals/{id}/skill"))).unwrap();
}

fn agent_repo(with: (&str, &str, u32), without: (&str, &str, u32)) -> Repo {
    let repo = Repo::new();
    define_skill(&repo, "t", &agent_eval());
    repo.commit();
    behave(&repo, with, without);
    repo.run();
    repo
}

fn skill_page(repo: &Repo, marker: &str) {
    repo.write("guide/skills/s.md", &format!("# 글\n\n{marker}\n<!-- /efg -->\n"));
}

/// 글을 새로 쓰게 한 다음 다시 검사한다.
fn gate(repo: &Repo) -> (i32, String) {
    skill_page(repo, "<!-- efg eval=t agent=t -->");
    repo.efg(&["check", "--fix"]);
    repo.efg(&["check"])
}

#[test]
fn a_page_without_agent_fails() {
    let repo = agent_repo(SAME, SAME);
    skill_page(&repo, "<!-- efg eval=t -->");
    repo.efg(&["check", "--fix"]);
    repo.check_fails("agent=");
    // 표시가 없는 글과 recipes/skills 밖의 글은 예전 규칙대로다.
    fs::remove_file(repo.0.join("guide/skills/s.md")).unwrap();
    repo.page("<!-- efg eval=t -->", "");
    repo.efg(&["check", "--fix"]);
    assert_eq!(repo.efg(&["check"]).0, 0);
}

#[test]
fn a_page_without_a_counting_record_fails() {
    let repo = Repo::new();
    define_skill(&repo, "t", &agent_eval());
    skill_page(&repo, "<!-- efg eval=t agent=t -->");
    let (code, text) = repo.efg(&["check"]);
    assert!(code == 1 && text.contains("기록이 없습니다"), "{text}");
}

#[test]
fn more_correct_answers_win() {
    let repo = agent_repo(("0", "0.01", 0), ("0", "0.01", 8));
    let (code, text) = gate(&repo);
    assert_eq!(code, 0, "{text}");
    let page = repo.read("guide/skills/s.md");
    assert!(page.contains("### AI 에이전트와 비교"), "{page}");
    assert!(page.contains(
        "이 글을 준 에이전트가 아무 정보도 주지 않은 에이전트보다 정답을 더 많이 맞혔습니다."
    ));
}

#[test]
fn a_tie_with_less_time_wins() {
    let repo = agent_repo(("0.05", "0.01", 0), ("0.4", "0.01", 0));
    let (code, text) = gate(&repo);
    assert_eq!(code, 0, "{text}");
    assert!(
        repo.read("guide/skills/s.md")
            .contains("정답 횟수는 뒤지지 않았고, 이 글을 준 에이전트가 시간을 ")
    );
}

#[test]
fn a_tie_with_less_cost_wins() {
    let repo = agent_repo(("0", "0.0043", 0), ("0", "0.0090", 0));
    let (code, text) = gate(&repo);
    assert_eq!(code, 0, "{text}");
    let page = repo.read("guide/skills/s.md");
    assert!(
        page.contains("정답 횟수는 뒤지지 않았고, 이 글을 준 에이전트가 금액을 52% 줄였습니다.")
    );
    assert!(page.contains("$0.0043"), "{page}");
}

#[test]
fn faster_but_clearly_more_expensive_fails() {
    let repo = agent_repo(("0.05", "0.0090", 0), ("0.4", "0.0043", 0));
    let (code, text) = gate(&repo);
    assert!(code == 1 && text.contains("금액이 더 많습니다"), "{text}");
    assert!(repo.read("guide/skills/s.md").contains("이기지 못했습니다."));
}

#[test]
fn equal_everything_fails() {
    let repo = agent_repo(SAME, SAME);
    let (code, text) = gate(&repo);
    assert!(code == 1 && text.contains("뚜렷한 차이가 없습니다"), "{text}");
}

#[test]
fn slower_fails() {
    let repo = agent_repo(("0.4", "0.01", 0), ("0.05", "0.01", 0));
    let (code, text) = gate(&repo);
    assert!(code == 1 && text.contains("시간이 더 깁니다"), "{text}");
}

#[test]
fn records_that_disagree_fail() {
    let repo = agent_repo(("0.05", "0.01", 0), ("0.4", "0.01", 0));
    behave(&repo, SAME, SAME);
    repo.run();
    let (code, text) = gate(&repo);
    assert!(code == 1 && text.contains("뚜렷한 차이가 없습니다"), "{text}");
}

#[test]
fn a_run_before_the_commit_does_not_count() {
    let repo = Repo::new();
    define_skill(&repo, "t", &agent_eval());
    behave(&repo, ("0", "0.01", 0), ("0", "0.01", 8));
    repo.run();
    let (code, text) = gate(&repo);
    assert!(code == 1 && text.contains("커밋한 뒤에 실행한 기록"), "{text}");
}

#[test]
fn another_eval_is_printed_and_the_same_eval_is_not_repeated() {
    let repo = Repo::new();
    define_skill(&repo, "t", &agent_eval());
    define_skill(&repo, "u", &agent_eval());
    repo.commit();
    behave(&repo, ("0", "0.01", 0), ("0", "0.01", 8));
    repo.run_as("u");
    skill_page(&repo, "<!-- efg eval=u agent=u -->");
    repo.efg(&["check", "--fix"]);
    let same = repo.read("guide/skills/s.md");
    assert_eq!(same.matches("### 측정 결과").count(), 1, "{same}");
    let compared = |page: &str| {
        page.split("### AI 에이전트와 비교").nth(1).map(|s| s.contains("- `without-g`: "))
    };
    assert_eq!(compared(&same), Some(false), "{same}");
    repo.run();
    skill_page(&repo, "<!-- efg eval=t agent=u -->");
    repo.efg(&["check", "--fix"]);
    let other = repo.read("guide/skills/s.md");
    assert_eq!(compared(&other), Some(true), "{other}");
    assert_eq!(other.matches("### 측정 결과").count(), 1, "{other}");
    assert_eq!(other.matches("[테스트 기록]").count(), 2, "{other}");
}

#[test]
fn the_agent_test_needs_the_right_shape() {
    let repo = Repo::new();
    repo.define(&Eval { metrics: &["pass_rate", "wall"], ..agent_eval() });
    skill_page(&repo, "<!-- efg eval=t agent=t -->");
    repo.check_fails("cost_usd");
    repo.define(&Eval { candidates: vec![("a", "true"), ("b", "true")], ..agent_eval() });
    repo.check_fails("without-");
}

#[test]
fn the_agent_gets_the_page_itself() {
    let repo = Repo::new();
    let body = "## 문제\n\n본문\n";
    let page =
        |marker: &str, inside: &str| format!("# 글\n\n{body}\n{marker}\n{inside}<!-- /efg -->\n");
    let copy = page("<!-- efg eval=t -->", "");
    define_skill(&repo, "t", &agent_eval());
    repo.write("evals/t/guide.md", &copy);
    repo.commit();
    behave(&repo, ("0", "0.01", 0), ("0", "0.01", 8));
    repo.run();
    repo.write("guide/recipes/r.md", &page("<!-- efg eval=t agent=t -->", ""));
    repo.efg(&["check", "--fix"]);
    // 표시의 속성이 달라도, 안쪽 내용이 채워져도 같은 글이다.
    let (_, text) = repo.efg(&["check"]);
    assert!(!text.contains("guide.md"), "{text}");
    repo.write("evals/t/guide.md", &copy.replace("본문", "다른 본문"));
    let (code, text) = repo.efg(&["check"]);
    assert!(code == 1 && text.contains("guide.md") && text.contains("다시 실행"), "{text}");
}

fn cost_only(with: &str, without: &str) -> (i32, String, String) {
    let repo = agent_repo(("0", with, 0), ("0", without, 0));
    let (code, text) = gate(&repo);
    (code, text, repo.read("guide/skills/s.md"))
}

#[test]
fn thirty_percent_cheaper_wins_and_twenty_nine_does_not() {
    let (code, text, _) = cost_only("0.71", "1.00");
    assert!(code == 1 && text.contains("금액은 29% 줄었습니다. 30% 이상이어야 합니다"), "{text}");
    let (code, text, page) = cost_only("0.70", "1.00");
    assert_eq!(code, 0, "{text}");
    assert!(
        page.contains("정답 횟수는 뒤지지 않았고, 이 글을 준 에이전트가 금액을 30% 줄였습니다."),
        "{page}"
    );
}

#[test]
fn a_small_time_win_fails_with_the_measured_size() {
    let repo = agent_repo(("0.3", "0.01", 0), ("0.4", "0.01", 0));
    let (code, text) = gate(&repo);
    assert!(code == 1 && text.contains("시간은 ") && text.contains("% 이상이어야"), "{text}");
}

#[test]
fn the_sentence_names_the_size_of_time_and_cost() {
    let repo = agent_repo(("0.05", "0.1", 0), ("0.4", "1.0", 0));
    let (code, text) = gate(&repo);
    assert_eq!(code, 0, "{text}");
    let page = repo.read("guide/skills/s.md");
    assert!(
        page.contains("이 글을 준 에이전트가 시간을 ")
            && page.contains("%, 금액을 90% 줄였습니다.")
    );
}

#[test]
fn twenty_points_more_accuracy_fails_even_when_significant() {
    let mut eval = agent_eval();
    eval.trials = 100;
    let repo = Repo::new();
    define_skill(&repo, "t", &eval);
    repo.commit();
    behave(&repo, SAME, ("0", "0.01", 20));
    repo.run();
    let (code, text) = gate(&repo);
    assert!(
        code == 1 && text.contains("정답률은 20%포인트 높았습니다. 30%포인트 이상이어야"),
        "{text}"
    );
}

#[test]
fn thirty_points_more_accuracy_wins() {
    let mut eval = agent_eval();
    eval.trials = 100;
    let repo = Repo::new();
    define_skill(&repo, "t", &eval);
    repo.commit();
    behave(&repo, SAME, ("0", "0.01", 30));
    repo.run();
    let (code, text) = gate(&repo);
    assert_eq!(code, 0, "{text}");
    assert!(repo.read("guide/skills/s.md").contains("정답률이 30%포인트 높았습니다."));
}

/// 정답이 두 단어인 케이스로, 에이전트에게 주는 파일 하나를 정의에 넣고 커밋한 뒤 실행한다.
fn leaky_repo(file: &str, text: &str, answer: &'static str) -> (i32, String) {
    let repo = Repo::new();
    let eval =
        Eval { cases: vec![("a", "match", false, answer.trim_end(), answer)], ..agent_eval() };
    define_skill(&repo, "t", &eval);
    repo.write(file, text);
    repo.commit();
    behave(&repo, ("0", "0.01", 0), ("0", "0.01", 8));
    repo.run();
    gate(&repo)
}

#[test]
fn a_guide_with_the_answer_of_a_case_fails() {
    let (code, text) = leaky_repo("evals/t/guide.md", "예시\n\nalpha beta\n", "alpha beta\n");
    assert!(
        code == 1 && text.contains("케이스 a의 정답") && text.contains("다른 데이터"),
        "{text}"
    );
    let (code, text) = leaky_repo("evals/t/skill/ref/x.md", "alpha beta", "alpha beta\n");
    assert!(code == 1 && text.contains("케이스 a의 정답"), "{text}");
    // 줄 단위로 보므로 다른 줄 안에 들어 있는 글자는 걸리지 않는다.
    let (code, text) = leaky_repo("evals/t/guide.md", "gamma alpha beta delta\n", "alpha beta\n");
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_one_word_answer_is_ignored() {
    let (code, text) = leaky_repo("evals/t/guide.md", "INCOMPLETE\n", "INCOMPLETE\n");
    assert_eq!(code, 0, "{text}");
}

#[test]
fn the_skill_pair_says_skill() {
    let repo = Repo::new();
    define_skill(&repo, "t", &agent_eval_for("skill"));
    repo.commit();
    behave_for(&repo, "skill", ("0", "0.01", 0), ("0", "0.01", 8));
    repo.run();
    let (code, text) = gate(&repo);
    assert_eq!(code, 0, "{text}");
    let page = repo.read("guide/skills/s.md");
    assert!(page.contains("이 스킬을 준 에이전트가") && !page.contains("이 글을 준"), "{page}");
}

#[test]
fn a_skill_page_without_a_test_fails() {
    let repo = agent_repo(SAME, SAME);
    repo.write(
        "guide/skills/s.md",
        "# 글\n\n## 출처\n\nhttps://example.com\n\n<!-- efg -->\n<!-- /efg -->\n",
    );
    repo.efg(&["check", "--fix"]);
    repo.check_fails("AI 에이전트와 비교한 테스트가 없습니다");
}

#[test]
fn a_skill_page_cannot_borrow_the_win_of_another_skill() {
    let repo = agent_repo(("0", "0.01", 0), ("0", "0.01", 8));
    assert_eq!(gate(&repo).0, 0);
    repo.write("skills/other/SKILL.md", "다른 스킬");
    repo.write("guide/skills/other.md", &repo.read("guide/skills/s.md"));
    repo.check_fails("skills/other");
}

#[test]
fn exactly_thirty_points_and_thirty_percent_count() {
    // 0.7 * 0.01은 부동소수점으로 0.0070보다 조금 작다.
    let repo = agent_repo(("0", "0.0070", 0), ("0", "0.0100", 0));
    let (code, text) = gate(&repo);
    assert_eq!(code, 0, "{text}");
    assert!(repo.read("guide/skills/s.md").contains("금액을 30% 줄였습니다."));
}
