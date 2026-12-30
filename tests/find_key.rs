//! skills/cloudtrail-key-activity/find_key.py가 읽지 않은 것이 있을 때 말없이 끝나지 않는지 본다.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

const KEY: &str = "AKIAIOSFODNN7EXAMPLE";

struct Logs(PathBuf);

impl Logs {
    /// 이 키의 이벤트가 하나 든 로그 a/1.json이 있는 폴더
    fn new(name: &str) -> Logs {
        let dir = std::env::temp_dir().join(format!("find-key-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let logs = Logs(dir);
        logs.write("in/a/1.json", &log("1"));
        logs
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// (exit code, 찾은 이벤트 수, stderr)
    fn find(&self) -> (i32, usize, String) {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("skills/cloudtrail-key-activity/find_key.py");
        let out =
            Command::new("python3").arg(script).arg(self.0.join("in")).arg(KEY).output().unwrap();
        let found = String::from_utf8(out.stdout).unwrap().lines().count();
        (out.status.code().unwrap(), found, String::from_utf8(out.stderr).unwrap())
    }
}

impl Drop for Logs {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn log(id: &str) -> String {
    format!(
        r#"{{"Records": [{{"eventID": "{id}", "eventTime": "2026-12-01T00:00:00Z", "userIdentity": {{"accessKeyId": "{KEY}"}}}}]}}"#
    )
}

#[test]
fn reads_plain_logs_and_skips_digests_and_hidden_files() {
    let logs = Logs::new("plain");
    logs.write("in/b/2.json", &log("2"));
    logs.write("in/b/digest.json", r#"{"digestStartTime": "2026-12-01T00:00:00Z"}"#);
    logs.write("in/.gitignore", "*.gz");
    logs.write("in/.DS_Store", "?");
    logs.write("in/.git/HEAD", "ref");
    logs.write("in/.git/refs/heads/main", "ref");
    logs.write("in/.hidden/3.json", &log("3"));
    assert_eq!(logs.find(), (0, 3, String::new()));
}

#[test]
fn says_so_when_something_was_not_read() {
    let logs = Logs::new("format");
    logs.write("in/lookup.json", r#"{"Events": [{"CloudTrailEvent": "{}"}]}"#);
    let (code, found, error) = logs.find();
    assert!(code == 1 && found == 1 && error.contains("lookup.json"), "{error}");

    let logs = Logs::new("link");
    logs.write("elsewhere/2.json", &log("2"));
    symlink(logs.0.join("elsewhere"), logs.0.join("in/linked")).unwrap();
    let (code, found, error) = logs.find();
    assert!(code == 1 && found == 1 && error.contains("linked"), "{error}");

    // 받다가 끊긴 rsync는 점으로 시작하는 임시 이름을 남긴다.
    for name in ["2.json.zip", ".2.json.gz.Ab12Cd", ".logs/2.gz"] {
        let logs = Logs::new("name");
        logs.write(&format!("in/{name}"), "?");
        let (code, found, error) = logs.find();
        assert!(code == 1 && found == 1 && error.contains(name), "{name}: {error}");
    }
}

#[test]
fn a_folder_without_permission_is_an_error() {
    let logs = Logs::new("closed");
    logs.write("in/closed/2.json", &log("2"));
    let closed = logs.0.join("in/closed");
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    // root는 권한과 상관없이 읽을 수 있다.
    let readable = fs::read_dir(&closed).is_ok();
    let (code, found, error) = logs.find();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
    if readable {
        assert_eq!((code, found), (0, 2), "{error}");
    } else {
        assert!(code == 1 && found == 1 && error.contains("closed"), "{error}");
    }
}
