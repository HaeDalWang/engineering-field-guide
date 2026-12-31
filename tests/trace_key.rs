//! skills/cloudtrail-temporary-keys/trace_key.py가 이어진 키를 따라가고, 따라가지 못하면 알리는지 본다.

use std::fs;
use std::path::Path;
use std::process::Command;

const KEY: &str = "AKIAIOSFODNN7EXAMPLE";
const HOME: &str = "111122223333";
const OTHER: &str = "444455556666";

/// 이벤트 하나. `rest`에는 요청과 응답을 넣는다.
fn event(id: &str, key: &str, name: &str, recipient: &str, rest: &str) -> String {
    format!(
        r#"{{"eventID": "{id}", "eventTime": "2026-12-01T00:00:0{id}Z", "eventName": "{name}", "recipientAccountId": "{recipient}",
            "userIdentity": {{"accountId": "{HOME}", "accessKeyId": "{key}"}}{rest}}}"#
    )
}

/// 새 키를 발급받은 요청의 나머지 부분
fn issued(request: &str, key: &str) -> String {
    format!(
        r#", "requestParameters": {{{request}}}, "responseElements": {{"credentials": {{"accessKeyId": "{key}"}}}}"#
    )
}

/// (exit code, 찾은 이벤트 수, stderr)
fn trace(name: &str, events: &[String]) -> (i32, usize, String) {
    let dir = std::env::temp_dir().join(format!("trace-key-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("1.json"), format!(r#"{{"Records": [{}]}}"#, events.join(","))).unwrap();
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/cloudtrail-temporary-keys/trace_key.py");
    let out = Command::new("python3").arg(script).arg(&dir).arg(KEY).output().unwrap();
    let _ = fs::remove_dir_all(&dir);
    let found = String::from_utf8(out.stdout).unwrap().lines().count();
    (out.status.code().unwrap(), found, String::from_utf8(out.stderr).unwrap())
}

#[test]
fn follows_keys_issued_from_keys() {
    let role = format!(r#""roleArn": "arn:aws:iam::{HOME}:role/a""#);
    let (code, found, error) = trace(
        "chain",
        &[
            event("1", KEY, "AssumeRole", HOME, &issued(&role, "ASIAFIRST0000EXAMPLE")),
            event(
                "2",
                "ASIAFIRST0000EXAMPLE",
                "AssumeRole",
                HOME,
                &issued(&role, "ASIASECOND000EXAMPLE"),
            ),
            event("3", "ASIASECOND000EXAMPLE", "ListBuckets", HOME, ""),
            event("4", "ASIASOMEONE00EXAMPLE", "ListBuckets", HOME, ""),
        ],
    );
    assert_eq!((code, found), (0, 3), "{error}");
}

#[test]
fn says_so_when_the_other_account_has_no_logs() {
    // AWS 문서의 예시처럼 AssumeRole을 부른 쪽 이벤트에 역할 쪽 계정이 적혀 있어도, 그 계정의 로그가 있는 것은 아니다.
    let role = format!(r#""roleArn": "arn:aws:iam::{OTHER}:role/a""#);
    for (name, recipient, request) in [
        ("AssumeRole", HOME, role.clone()),
        ("AssumeRole", OTHER, role.clone()),
        ("AssumeRoot", HOME, format!(r#""targetPrincipal": "{OTHER}""#)),
        ("AssumeRoot", HOME, format!(r#""targetPrincipal": "arn:aws:iam::{OTHER}:root""#)),
    ] {
        let call = event("1", KEY, name, recipient, &issued(&request, "ASIAFIRST0000EXAMPLE"));
        let (code, found, error) = trace("account", std::slice::from_ref(&call));
        assert!(code == 1 && found == 1 && error.contains(OTHER), "{name} {request}: {error}");

        let there = event("2", "ASIAFIRST0000EXAMPLE", "ListBuckets", OTHER, "");
        let (code, found, error) = trace("account", &[call, there]);
        assert_eq!((code, found), (0, 2), "{name} {request}: {error}");
    }
}

#[test]
fn says_so_when_the_new_key_is_unknown() {
    let names = [
        "AssumeRoot",
        "GetSessionToken",
        "GetScopedCredentials",
        "GetDelegatedAccessToken",
        "GetWebIdentityToken",
        "CreateAccessKey",
        "CreateOAuth2Token",
        "RunInstances",
        "CreateFunction20150331",
    ];
    let all = |rest: &str| -> Vec<String> {
        names.iter().zip(1..).map(|(n, i)| event(&format!("{i}"), KEY, n, HOME, rest)).collect()
    };
    let (code, found, error) = trace("unknown", &all(r#", "responseElements": null"#));
    assert_eq!((code, found), (1, names.len()), "{error}");
    for name in names {
        assert!(error.contains(&format!("    {name} 1건")), "{name}: {error}");
    }

    // 실패한 요청으로는 새 키가 생기지 않는다.
    let (code, found, error) = trace("failed", &all(r#", "errorCode": "AccessDenied""#));
    assert_eq!((code, found), (0, names.len()), "{error}");
}
