//! 버리는 git 저장소에 작은 평가를 만들고 efg 실행 파일을 부른다.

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

/// 정답을 맞히되, 호출 순번 n에 따라 다르게 움직이는 후보를 만들 때 앞에 붙인다.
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
        let dir = self.0.join("evals/t");
        let _ = fs::remove_dir_all(&dir);
        for (id, expect, _, input, answer) in &eval.cases {
            self.write(&format!("evals/t/data/{id}/input/f"), &format!("{input}\n"));
            if *expect == "match" {
                self.write(&format!("evals/t/data/{id}/expected.txt"), answer);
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
        self.write("evals/t/eval.toml", &text);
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

    /// 실험이 성공해야 하고, 새 근거 폴더의 경로를 돌려준다.
    fn run(&self) -> String {
        let before = self.experiments();
        if let Some(last) = before.last() {
            // id가 초 단위라 같은 초에 두 번 돌릴 수 없다.
            std::thread::sleep(std::time::Duration::from_millis(1100));
            assert!(!last.ends_with(".tmp"));
        }
        let (code, text) = self.efg(&["run", "t"]);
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
        let at = page.find("검증 등급 ").unwrap() + "검증 등급 ".len();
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
    let timing = report.split("## 시간을 잰 결과").nth(1).unwrap().split("\n## ").next().unwrap();
    assert!(timing.contains("`good`") && !timing.contains("`bad`"), "{timing}");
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
    assert!(repo.read(&format!("{e}/report.md")).contains("가장 빠른 방법은 `fast`"));

    // 10판 중 한 판만 져도 1등이 아니다. 호출 1은 시행, 2는 몸풀기다.
    let spiky = leak(format!("{COUNT}[ $n -eq 7 ] && sleep 0.6 || sleep 0.05; cat \"$INPUT/f\""));
    repo.define(&timed(10, vec![("spiky", spiky), ("slow", slow)]));
    let e = repo.run();
    let report = repo.read(&format!("{e}/report.md"));
    assert!(report.contains("뚜렷한 1등이 없다"), "{report}");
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
    assert!(report.contains("`tokens`: 값이 가장 낮은 방법은 `skill`(100), 다음은 `bare`(통과 기준 미달)(200). 10판을 모두 이겼다."), "{report}");
    assert!(
        report.contains("10/10 정답 · `tokens` 200") && report.contains("0/10 정답 |"),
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
    assert!(text.contains("`writer`") && text.contains("입력을 바꿨다"), "{text}");
    assert!(repo.experiments().is_empty());
}

#[test]
fn dataset_hash_mismatch_stops_the_run() {
    let repo = Repo::new();
    repo.define(&Eval::default());
    repo.write("evals/t/data/a/input/f", "changed\n");
    let (code, text) = repo.efg(&["run", "t"]);
    assert_eq!(code, 2);
    assert!(text.contains("데이터 해시가 다르다"), "{text}");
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
    // 작업 폴더 전체(데이터, 정의 복사본, 후보 폴더)를 뒤진다.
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
    repo.check_fails("SHA256SUMS가 efg가 쓴 것과 다르다");
    repo.write(&format!("{e}/SHA256SUMS"), &sums);
    repo.write(&format!("{e}/raw/good/a.1.out"), "other\n");
    repo.check_fails("파일이 바뀌었다");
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
    repo.check_fails("다시 채점한 결과가 기록과 다르다");
}

#[test]
fn check_finds_a_deleted_experiment() {
    let repo = Repo::new();
    repo.define(&Eval::default());
    let e = repo.run();
    repo.commit();
    assert_eq!(repo.efg(&["check"]).0, 0);
    fs::remove_dir_all(repo.0.join(&e)).unwrap();
    repo.check_fails("작업 폴더에서 바뀌었다");
    repo.commit();
    repo.check_fails("지운 기록이 git에 있다");
}

#[test]
fn changed_definition_makes_evidence_stale() {
    let repo = Repo::new();
    repo.define(&Eval::default());
    repo.run();
    assert_eq!(repo.fixed_level(), "L2");
    repo.define(&with(vec![("good", "cat \"$INPUT/f\" ")]));
    let (_, text) = repo.efg(&["check"]);
    assert!(text.contains("지난 정의의 실험 1건은 세지 않음"), "{text}");
    assert_eq!(repo.fixed_level(), "L0");
}

/// 후보 둘을 10번씩 재는 평가. 모든 조건을 갖추면 L3다.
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
    // 20ms보다 짧으면 잰 것으로 치지 않는다.
    let instant = timed(10, vec![("good", "cat \"$INPUT/f\""), ("other", "cat \"$INPUT/f\"")]);
    assert_eq!(level_of(Eval { trials: 3, ..instant }, true), "L2");
}

#[test]
fn level_two_needs_problem_and_three_trials() {
    assert_eq!(level_of(Eval { problem: false, ..Eval::default() }, true), "L1");
    assert_eq!(level_of(Eval { trials: 2, ..Eval::default() }, true), "L1");
    // 후보가 하나뿐이라 잰 비교가 없다.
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
        page.contains("맞게 답한 방법: `good`\n") && page.contains("틀린 방법:\n\n- `flaky`"),
        "{page}"
    );
}

#[test]
fn stale_block_is_reported_then_fixed() {
    let repo = Repo::new();
    repo.define(&Eval::default());
    repo.run();
    repo.page("<!-- efg eval=t -->", "");
    repo.check_fails("근거 블록이 근거와 다르다");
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
    assert!(code == 1 && text.contains("근거에 없는 코드 블록"), "{text}");
    let (_, text) = page("```bash\ncat \"$INPUT\n```\n");
    assert!(text.contains("근거에 없는 코드 블록"), "줄 일부만 같은 것은 안 된다: {text}");
    // 줄 맨 앞이 아닌 곳의 코드 블록, 들여 쓴 코드, 더 깊이 들여 쓴 가짜 닫는 줄
    for moved in ["> ```\n> hello\n> ```\n", "- ```\n  hello\n  ```\n", "1. ~~~\n", "  ```\n"] {
        let (code, text) = page(moved);
        assert!(code == 1 && text.contains("줄 맨 앞에서"), "{moved}: {text}");
    }
    for indented in ["\n    rm -rf x\n", "## 제목\n\trm -rf x\n"] {
        let (code, text) = page(indented);
        assert!(code == 1 && text.contains("``` 블록으로 적는다"), "{indented}: {text}");
    }
    let (_, text) = page("```\n    ```\nrm -rf x\n```\n");
    assert!(text.contains("근거에 없는 코드 블록"), "{text}");
    // 짝 없는 백틱 뒤의 글은 화면에 그대로 보인다.
    let (_, text) = page("` 이것이 가장 빠르다\n");
    assert!(text.contains("\"빠르\""), "{text}");
    let (_, text) = page("```bash\necho no\n```\n");
    assert!(text.contains("실패한 명령을 싣고 있다 (후보 `bad`)"), "{text}");
    let (_, text) = page("이 방법이 가장 빠르다.\nThis is the Best way.\n");
    assert!(text.contains("\"빠르\"") && text.contains("\"best\""), "{text}");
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
        text.contains("L2 이상이어야 한다")
            && text.contains("`## 실패 조건` 제목이 없다")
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
    let expected = "틀린 방법:\n\n- `bad`\n  - 케이스 a → 1건 중 1건을 빠뜨리고 없는 1건을 더한 채 정상 종료했다.\n  - 케이스 b → 실패로 끝나야 하는데 정상 종료했다.\n";
    assert!(page.contains(expected), "{page}");
}

#[test]
fn output_of_a_failed_candidate_proves_nothing() {
    let repo = Repo::new();
    repo.define(&with(vec![("good", "cat \"$INPUT/f\""), ("bad", "echo wrong-answer")]));
    repo.run();
    repo.page("<!-- efg eval=t -->", "```\nwrong-answer\n```\n");
    let (code, text) = repo.efg(&["check", "--fix"]);
    assert!(code == 1 && text.contains("근거에 없는 코드 블록"), "{text}");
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
        report
            .contains("- 정답률: `all` 15번 중 15번, `some` 15번 중 14번. 차이를 확인하지 못했다."),
        "{report}"
    );
    assert!(
        report.contains("## 문제\n\nd\n\n- 성공: s\n- 실패: f\n")
            && report.contains("## 재는 값\n\n- 정답률: w\n"),
        "{report}"
    );
    repo.write("state/n", "0");
    repo.define(&eval(8));
    let report = repo.read(&format!("{}/report.md", repo.run()));
    assert!(
        report.contains(
            "`some` 15번 중 8번. `all`의 정답률이 더 높고, 우연으로 보기 어려운 차이다(p < 0.05)."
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
    let expected = "`tokens`: 값이 가장 낮은 방법은 `a`(10), 다음은 `b`(통과 기준 미달)(50). 10판을 모두 이겼다.";
    assert!(report.contains(expected), "{report}");
    assert_eq!(repo.fixed_level(), "L3");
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
