mod agent;
mod check;
mod def;
mod exec;
mod files;
mod guide;
mod judge;
mod record;
mod report;
mod run;
mod stats;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "사용법:
  efg run <테스트 이름>   테스트를 실행하고 결과를 evidence/에 저장합니다
  efg check [--fix]       저장된 결과를 다시 채점하고, guide/ 글의 테스트 결과가 맞는지 검사합니다
                          --fix를 붙이면 글의 테스트 결과를 새로 씁니다";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if !matches!(args[..], ["run", _] | ["check"] | ["check", "--fix"])
        || matches!(args[..], ["run", id] if !def::is_id(id))
    {
        return fail(USAGE);
    }
    let Some(root) = find_root() else {
        return fail("evals/ 폴더를 찾지 못했습니다. 저장소 폴더 안에서 실행하세요.");
    };
    let outcome = match args[..] {
        ["run", id] => run::run(&root, id).map(|()| ExitCode::SUCCESS),
        _ => check::check(&root, args.len() == 2).map(|clean| ExitCode::from(u8::from(!clean))),
    };
    outcome.unwrap_or_else(|message| fail(&message))
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::from(2)
}

fn find_root() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    cwd.ancestors().find(|dir| dir.join("evals").is_dir()).map(PathBuf::from)
}
