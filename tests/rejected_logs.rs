//! skills/fluent-bit-rejected-logs/rejected_logs.py를 실제 Fluent Bit이 찍은 로그에 실행해 본다.
//!
//! tests/fluent-bit/*.log는 Fluent Bit 4.2.0과 5.2.2로 app.log(직접 만든 로그 40건)를 OpenSearch 2.13.0에 보내며 받은 출력이다.
//! 네 번 모두 `Log_Level info`, `Trace_Error On`, `Retry_Limit 1`이고, 색인에는 40건 중 32건만 남았다.
//! app.log에서 거절될 로그는 8건이다: labels.app이 객체인 4건, status가 글자인 3건, user가 객체가 아닌 1건.

use std::fs;
use std::path::Path;
use std::process::Command;

/// (exit code, stdout, stderr)
fn run(name: &str, text: &str) -> (i32, String, String) {
    let dir = std::env::temp_dir().join(format!("rejected-logs-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("pod.log"), text).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("skills/fluent-bit-rejected-logs/rejected_logs.py");
    let out = Command::new("python3").arg(script).arg(&dir).output().unwrap();
    let _ = fs::remove_dir_all(&dir);
    let utf8 = |b| String::from_utf8(b).unwrap();
    (out.status.code().unwrap(), utf8(out.stdout), utf8(out.stderr))
}

fn real(name: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fluent-bit/{name}.log")),
    )
    .unwrap()
}

fn expected(index: &str) -> String {
    [("kubernetes.labels.app", 4), ("status", 3), ("user", 1)]
        .map(|(field, n)| format!("{index}\tmapper_parsing_exception\t{field}\t{n}\n"))
        .concat()
}

#[test]
fn counts_rejected_records_in_real_logs() {
    for name in ["opensearch-4.2.0", "opensearch-5.2.2", "es-5.2.2"] {
        let (code, list, error) = run(name, &real(name));
        assert_eq!((code, list), (0, expected(&name.replace('.', "-"))), "{name}: {error}");
    }
}

/// 이 버전의 es는 8건을 버리고도 아무것도 찍지 않는다. 0건이라고 답하면 안 된다.
#[test]
fn does_not_say_zero_when_es_loses_records_silently() {
    let log = real("es-4.2.0");
    assert!(!log.contains("cannot be retried") && !log.contains("error"));
    for (name, text) in [("es", log.clone()), ("no-version", log.replace("Fluent Bit v4.2.0", ""))]
    {
        let (code, list, error) = run(name, &text);
        assert_eq!((code, list.as_str()), (1, ""), "{name}: {error}");
        assert!(error.contains("`es`"), "{name}: {error}");
    }
}

#[test]
fn stops_when_the_reason_is_not_in_the_log() {
    let without_trace: String = real("opensearch-5.2.2")
        .split_inclusive('\n')
        .filter(|line| !line.contains("error: Output"))
        .collect();
    let (code, list, error) = run("no-trace", &without_trace);
    assert_eq!((code, list.as_str()), (1, ""), "{error}");
    assert!(error.contains("Trace_Error On"), "{error}");
}
