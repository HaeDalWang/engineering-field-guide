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
  efg run <eval-id>     실험하고 근거를 evidence/에 남긴다
  efg check [--fix]     근거를 다시 채점하고, guide/의 글이 근거와 맞는지 본다";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let command = match args[..] {
        ["run", id] if def::is_id(id) => Command::Run(id),
        ["check"] => Command::Check(false),
        ["check", "--fix"] => Command::Check(true),
        _ => return fail(USAGE),
    };
    let Some(root) = find_root() else {
        return fail("evals/ 폴더가 있는 상위 폴더를 찾지 못했다.");
    };
    let outcome = match command {
        Command::Run(id) => run::run(&root, id).map(|()| ExitCode::SUCCESS),
        Command::Check(fix) => {
            check::check(&root, fix).map(|clean| ExitCode::from(u8::from(!clean)))
        }
    };
    outcome.unwrap_or_else(|message| fail(&message))
}

enum Command<'a> {
    Run(&'a str),
    Check(bool),
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::from(2)
}

fn find_root() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    cwd.ancestors().find(|dir| dir.join("evals").is_dir()).map(PathBuf::from)
}
