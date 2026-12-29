//! 폴더 목록, 복사, 트리 해시.

use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub fn text_error(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}

/// dir 아래 일반 파일의 상대 경로(바이트 순). 심볼릭 링크가 있으면 오류다.
/// `find -type f`는 링크를 조용히 건너뛰므로, 허용하면 해시에 안 잡히는 파일이 생긴다.
pub fn list(dir: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    walk(dir, "", None, &mut found)?;
    found.sort();
    Ok(found)
}

/// 정의 폴더용. 링크를 따라가고 .DS_Store, __pycache__는 뺀다. 따라간 링크의 실제 위치도 돌려준다.
pub fn list_definition(dir: &Path) -> Result<(Vec<String>, Vec<PathBuf>), String> {
    let (mut found, mut links) = (Vec::new(), Vec::new());
    walk(dir, "", Some(&mut links), &mut found)?;
    found.sort();
    Ok((found, links))
}

fn walk(
    dir: &Path,
    prefix: &str,
    mut links: Option<&mut Vec<PathBuf>>,
    found: &mut Vec<String>,
) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| text_error(dir, e))? {
        let entry = entry.map_err(|e| text_error(dir, e))?;
        let path = entry.path();
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|n| !n.contains(['\n', '\\'])) else {
            return Err(format!("{}: 쓸 수 없는 파일 이름이다", path.display()));
        };
        if links.is_some() && (name == ".DS_Store" || name == "__pycache__") {
            continue;
        }
        let mut kind = entry.file_type().map_err(|e| text_error(&path, e))?;
        if kind.is_symlink() {
            let Some(links) = links.as_deref_mut() else {
                return Err(format!("{}: 심볼릭 링크는 쓸 수 없다", path.display()));
            };
            links.push(fs::canonicalize(&path).map_err(|e| text_error(&path, e))?);
            kind = fs::metadata(&path).map_err(|e| text_error(&path, e))?.file_type();
        }
        let relative = format!("{prefix}{name}");
        if kind.is_dir() {
            walk(&path, &format!("{relative}/"), links.as_deref_mut(), found)?;
        } else if kind.is_file() {
            found.push(relative);
        } else {
            return Err(format!("{}: 일반 파일이 아니다", path.display()));
        }
    }
    Ok(())
}

pub fn copy(from: &Path, to: &Path, files: &[String]) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| text_error(to, e))?;
    for file in files {
        let target = to.join(file);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| text_error(parent, e))?;
        }
        fs::copy(from.join(file), &target).map_err(|e| text_error(&target, e))?;
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// 조금씩 읽는다. 실행기가 커지면 Linux에서 후보의 최대 메모리가 부풀려진다.
pub fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| text_error(path, e))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(|e| text_error(path, e))?;
        if n == 0 {
            return Ok(hex(&hasher.finalize()));
        }
        hasher.update(&buffer[..n]);
    }
}

/// `shasum -a 256` 형식의 목록.
pub fn manifest(dir: &Path, files: &[String]) -> Result<String, String> {
    files.iter().map(|f| Ok(format!("{}  {f}\n", hash_file(&dir.join(f))?))).collect()
}

pub fn hash_text(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

pub fn tree_hash(dir: &Path) -> Result<String, String> {
    Ok(hash_text(&manifest(dir, &list(dir)?)?))
}

/// 저장소의 evals/<id>/ 를 지금 상태 그대로 해시한다.
pub fn definition_hash(dir: &Path) -> Result<String, String> {
    Ok(hash_text(&manifest(dir, &list_definition(dir)?.0)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_hash_equals_shell_pipeline() {
        let dir = std::env::temp_dir().join(format!("efg-hash-{}", std::process::id()));
        for (name, body) in [
            ("b.txt", "b"),
            ("a/z", "zz"),
            ("a-b", ""),
            (".hidden", "h"),
            ("Z", "upper"),
            ("sp ace/한글", "k"),
        ] {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, body).unwrap();
        }
        let pipeline = r"find . -type f | sed 's|^\./||' | LC_ALL=C sort | tr '\n' '\0' | xargs -0 shasum -a 256";
        let shell = std::process::Command::new("bash")
            .args(["-c", pipeline])
            .current_dir(&dir)
            .output()
            .unwrap();
        let expected = hash_text(&String::from_utf8(shell.stdout).unwrap());
        let actual = tree_hash(&dir);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(actual.unwrap(), expected);
    }
}
