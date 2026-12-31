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
    // 시작 부분이 없거나 info를 끈 로그에는 es를 쓴다는 줄이 없다.
    let quiet = "[2026/12/31 05:44:59.700000000] [ warn] [input:tail:tail.0] error reading file\n";
    for (name, text) in [
        ("es", log.clone()),
        ("no-version", log.replace("Fluent Bit v4.2.0", "")),
        ("no-start", quiet.into()),
        ("warn-level", format!("Fluent Bit v4.2.0\n{quiet}")),
    ] {
        let (code, list, error) = run(name, &text);
        assert_eq!((code, list.as_str()), (1, ""), "{name}: {error}");
        assert!(error.contains("`es`"), "{name}: {error}");
    }
}

/// 4.2.0은 201과 409가 섞인 응답도 실패로 보고, 재시도가 끝나면 포기했다고 찍는다. 이때 버려진 로그는 없다.
#[test]
fn counts_nothing_when_every_record_was_stored() {
    let stamp = "[2026/12/31 05:44:59.700000000]";
    let engine = "task_id=0, input=tail.0 > output=opensearch.0";
    let body = |a: i32, b: i32| {
        let item = |status| format!(r#"{{"create":{{"_index":"i","_id":"x","status":{status}}}}}"#);
        format!(r#"{{"took":1,"errors":true,"items":[{},{}]}}"#, item(a), item(b))
    };
    let first = body(201, 429);
    let last = body(409, 201);
    let log = format!(
        "Fluent Bit v4.2.0\n\
         {first}{stamp} [ warn] [engine] failed to flush chunk '1-1.flb', retry in 6 seconds: {engine} (out_id=0)\n\
         {last}{stamp} [error] [engine] chunk '1-1.flb' cannot be retried: {engine}\n"
    );
    let (code, list, error) = run("all-stored", &log);
    assert_eq!((code, list.as_str()), (0, ""), "{error}");
    assert!(error.contains("`es` 출력도 있는지"), "{error}");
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
