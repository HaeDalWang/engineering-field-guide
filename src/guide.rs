//! guide/ 의 글이 근거와 맞는지 본다.

use crate::check::{Evidence, Problems};
use crate::def::{self, Definition};
use crate::files;
use crate::record::{Experiment, Status};
use crate::report;
use crate::stats;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const LEVEL_NAMES: [&str; 4] = ["조사만 함", "실행 확인", "문제 해결 확인", "비교 평가됨"];
const RECIPE_HEADINGS: [&str; 9] = [
    "문제",
    "전제 조건",
    "입력",
    "기대 출력",
    "실행 순서",
    "검증 방법",
    "실패 조건",
    "근거",
    "알려진 한계",
];
const KOREAN_CLAIMS: [&str; 12] = [
    "빠르",
    "빠른",
    "빨라",
    "빨리",
    "느리",
    "느린",
    "최고",
    "최적",
    "추천",
    "권장",
    "우수",
    "효율적",
];
const WHOLE_WORDS: [&str; 14] = [
    "l0",
    "l1",
    "l2",
    "l3",
    "faster",
    "fastest",
    "slower",
    "slowest",
    "better",
    "best",
    "superior",
    "outperform",
    "recommend",
    "efficient",
];

#[derive(Default)]
struct Page {
    /// 여는 표시의 줄 번호와 내용, 닫는 표시의 줄 번호 (0부터)
    opens: Vec<(usize, String)>,
    closes: Vec<usize>,
    /// (여는 줄 번호, 내용)
    fences: Vec<(usize, Vec<String>)>,
    /// 근거 블록, 코드 블록 밖의 줄
    prose: Vec<(usize, String)>,
}

/// ``` 또는 ~~~ 로 시작하면 (문자, 개수).
fn fence_mark(line: &str) -> Option<(char, usize)> {
    let mark = line.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let length = line.chars().take_while(|c| *c == mark).count();
    // ```a``` 처럼 뒤에 백틱이 또 있으면 코드 블록이 아니라 글 속 코드다.
    (length >= 3 && !(mark == '`' && line[length..].contains('`'))).then_some((mark, length))
}

fn unquote(mut line: &str) -> &str {
    while let Some(rest) = line.trim_start().strip_prefix('>') {
        line = rest.strip_prefix(' ').unwrap_or(rest);
    }
    line
}

fn parse(text: &str) -> Page {
    let mut page = Page::default();
    // (문자, 개수, 들여쓰기, 인용문 안인가)
    let mut open: Option<(char, usize, usize, bool)> = None;
    let mut in_block = false;
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if let Some((mark, length, indent, quoted)) = open {
            // 인용문 밖의 코드에서 줄 앞의 >는 명령의 일부다.
            let inner = if quoted { unquote(line) } else { line };
            let closing = inner.trim();
            let spaces = inner.len() - inner.trim_start_matches(' ').len();
            // 더 깊이 들여 쓴 ```는 화면에서 닫는 줄이 아니라 코드 내용이다.
            if closing.len() >= length && closing.chars().all(|c| c == mark) && spaces <= indent + 3
            {
                open = None;
            } else if let Some((_, body)) = page.fences.last_mut() {
                body.push(inner[spaces.min(indent)..].to_string());
            }
        } else if trimmed == "<!-- /efg -->" {
            page.closes.push(number);
            in_block = false;
        } else if trimmed.starts_with("<!-- efg") {
            page.opens.push((number, trimmed.to_string()));
            in_block = true;
        } else if !in_block {
            let inner = unquote(line);
            let start = inner.trim_start();
            // 목록 안의 코드 블록("- ```")도 코드 블록이다.
            let start =
                start.strip_prefix("- ").or_else(|| start.strip_prefix("* ")).unwrap_or(start);
            if let Some((mark, length)) = fence_mark(start) {
                open = Some((
                    mark,
                    length,
                    inner.len() - start.len(),
                    line.trim_start().starts_with('>'),
                ));
                page.fences.push((number, Vec::new()));
            } else {
                page.prose.push((number, line.to_string()));
            }
        }
    }
    page
}

/// 글 속 코드(`...`)와 링크 주소를 뺀다.
fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        let ticks = rest[start..].len() - rest[start..].trim_start_matches('`').len();
        let after = &rest[start + ticks..];
        let mut close = None;
        let mut from = 0;
        while let Some(at) = after[from..].find('`').map(|i| from + i) {
            let run = after[at..].len() - after[at..].trim_start_matches('`').len();
            if run == ticks {
                close = Some(at);
                break;
            }
            from = at + run;
        }
        out.push_str(&rest[..start]);
        out.push(' ');
        match close {
            Some(at) => rest = &after[at + ticks..],
            None => rest = after,
        }
    }
    out.push_str(rest);
    while let Some(start) = out.find("http://").or_else(|| out.find("https://")) {
        let end = out[start..]
            .find(|c: char| !c.is_ascii_graphic() || ")>]\"".contains(c))
            .map_or(out.len(), |i| start + i);
        out.replace_range(start..end, " ");
    }
    out
}

fn claims(line: &str) -> Vec<String> {
    let text = plain(line).to_lowercase();
    let words: BTreeSet<&str> = text.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let mut found: Vec<String> =
        WHOLE_WORDS.iter().filter(|w| words.contains(*w)).map(|w| w.to_string()).collect();
    found.extend(KOREAN_CLAIMS.iter().filter(|w| text.contains(*w)).map(|w| w.to_string()));
    found
}

/// 앞뒤 빈 줄과 줄 끝 공백을 없애고, 줄 단위로만 맞도록 앞뒤에 줄바꿈을 붙인다.
fn normalize<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    let lines: Vec<&str> = lines.map(str::trim_end).collect();
    let first = lines.iter().position(|l| !l.is_empty()).unwrap_or(lines.len());
    let last = lines.iter().rposition(|l| !l.is_empty()).map_or(first, |i| i + 1);
    format!("\n{}\n", lines[first..last].join("\n"))
}

fn contains(text: &str, code: &str) -> bool {
    normalize(text.lines()).contains(code)
}

struct Grade {
    level: usize,
    missing: Vec<String>,
    counted: usize,
    stale: usize,
    block: String,
    definition: Option<Definition>,
    passing: BTreeSet<String>,
    /// 코드 블록이 있을 수 있는 곳: 정의 파일과 원본 출력
    sources: Vec<String>,
}

fn grade(
    root: &Path,
    evidence: &[Evidence],
    sound: bool,
    eval: &str,
    candidate: Option<&str>,
    depth: usize,
) -> Result<Grade, String> {
    let source = root.join("evals").join(eval);
    let path = source.join("eval.toml");
    let definition =
        def::parse(&fs::read_to_string(&path).map_err(|e| files::text_error(&path, e))?)?;
    if let Some(id) = candidate
        && !definition.candidates.iter().any(|c| c.id == id)
    {
        return Err(format!("평가 {eval}에 후보 {id}가 없다"));
    }
    let hash = files::definition_hash(&source)?;
    let (mut counted, stale): (Vec<&Experiment>, Vec<&Experiment>) = evidence
        .iter()
        .map(|e| &e.experiment)
        .filter(|e| e.evaluation_id == eval)
        .partition(|e| e.definition_sha256 == hash);
    counted
        .sort_by(|a, b| (&a.started_at, &a.experiment_id).cmp(&(&b.started_at, &b.experiment_id)));
    let passing = report::passing(&definition, &counted);
    let mine: BTreeSet<String> =
        passing.iter().filter(|id| candidate.is_none_or(|c| c == id.as_str())).cloned().collect();

    let mut missing = Vec::new();
    let level = if !sound {
        missing.push("근거에 문제가 있어 등급을 계산하지 않았다".into());
        0
    } else if mine.is_empty() {
        missing.push(match candidate {
            _ if counted.is_empty() => "L1: 지금 정의로 돌린 실험이 없다".into(),
            Some(id) => format!("L1: 후보 {id}가 모든 실험에서 통과해야 한다"),
            None => "L1: 모든 실험에서 통과한 후보가 있어야 한다".into(),
        });
        0
    } else {
        if definition.problem.is_none() {
            missing.push("L2: 정의에 [problem]이 있어야 한다".into());
        }
        if definition.protocol.trials < 3 {
            missing.push("L2: protocol.trials가 3 이상이어야 한다".into());
        }
        if !missing.is_empty() {
            1
        } else {
            let committed: Vec<_> = counted.iter().filter(|e| e.committed_before_run).collect();
            if committed.is_empty() {
                missing.push("L3: 정의를 커밋한 뒤에 돌린 실험이 있어야 한다".into());
            }
            if definition.limitations.is_empty() {
                missing.push("L3: 정의에 limitations를 적어야 한다".into());
            }
            let pool = if committed.is_empty() { counted.iter().collect() } else { committed };
            if !pool.iter().any(|e| stats::measured(&definition, e, &mine)) {
                missing.push(
                    "L3: 다른 후보와 실제로 잰 비교(10판 이상 또는 시행 10번 이상)가 있어야 한다"
                        .into(),
                );
            }
            if missing.is_empty() { 3 } else { 2 }
        }
    };

    let mut block = format!("**검증 등급 L{level}: {}**", LEVEL_NAMES[level]);
    if sound && !counted.is_empty() {
        block = format!(
            "{block}\n\n{}",
            report::summary(&definition, &counted, &passing, Some(&"../".repeat(depth)))
        );
    }

    let mut sources = Vec::new();
    let read = |p: &Path| {
        fs::read(p)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .map_err(|e| files::text_error(p, e))
    };
    for file in files::list_definition(&source)?.0.iter().filter(|f| *f != "eval.toml") {
        sources.push(read(&source.join(file))?);
    }
    for e in &counted {
        let raw = root.join("evidence").join(&e.experiment_id).join("raw");
        if raw.is_dir() {
            for file in files::list(&raw)? {
                sources.push(read(&raw.join(file))?);
            }
        }
    }
    Ok(Grade {
        level,
        missing,
        counted: counted.len(),
        stale: stale.len(),
        block,
        passing,
        sources,
        definition: Some(definition),
    })
}

fn no_evaluation() -> Grade {
    Grade {
        level: 0,
        missing: vec!["L1: 평가를 정의하고 돌려야 한다".into()],
        counted: 0,
        stale: 0,
        block: format!("**검증 등급 L0: {}**", LEVEL_NAMES[0]),
        definition: None,
        passing: BTreeSet::new(),
        sources: Vec::new(),
    }
}

fn marker(line: &str) -> Option<(Option<&str>, Option<&str>)> {
    let inner = line.strip_prefix("<!-- efg")?.strip_suffix("-->")?;
    let words: Vec<&str> = inner.split_whitespace().collect();
    match words[..] {
        [] => Some((None, None)),
        [eval] => Some((Some(eval.strip_prefix("eval=").filter(|e| def::is_id(e))?), None)),
        [eval, candidate] => Some((
            Some(eval.strip_prefix("eval=").filter(|e| def::is_id(e))?),
            Some(candidate.strip_prefix("candidate=").filter(|c| def::is_id(c))?),
        )),
        _ => None,
    }
}

pub fn check(
    root: &Path,
    evidence: &[Evidence],
    sound: bool,
    fix: bool,
    problems: &mut Problems,
) -> Result<(), String> {
    let guide = root.join("guide");
    if !guide.is_dir() {
        return Ok(());
    }
    // 링크된 글이 검사에서 빠지지 않도록, 링크가 있으면 목록 만들기가 실패한다.
    for file in files::list(&guide)?.iter().filter(|f| f.ends_with(".md")) {
        check_page(root, evidence, sound, fix, file, problems)?;
    }
    Ok(())
}

fn check_page(
    root: &Path,
    evidence: &[Evidence],
    sound: bool,
    fix: bool,
    file: &str,
    problems: &mut Problems,
) -> Result<(), String> {
    let name = format!("guide/{file}");
    let path = root.join(&name);
    let text = fs::read_to_string(&path).map_err(|e| files::text_error(&path, e))?;
    let page = parse(&text);
    let block = match (&page.opens[..], &page.closes[..]) {
        ([(open, line)], [close]) if open < close => Some((*open, *close, line.as_str())),
        _ => None,
    };
    let mut grade_or_none = None;
    match block {
        None => problems.add(
            &name,
            page.opens.get(1).map_or(1, |o| o.0 + 1),
            "근거 블록(<!-- efg ... --> 와 <!-- /efg -->)이 정확히 하나 있어야 한다",
        ),
        Some((open, _, line)) => match marker(line) {
            None => problems.add(&name, open + 1, "근거 블록의 여는 줄을 읽지 못했다"),
            Some((None, _)) => grade_or_none = Some(no_evaluation()),
            Some((Some(eval), candidate)) => {
                match grade(root, evidence, sound, eval, candidate, name.matches('/').count()) {
                    Ok(grade) => grade_or_none = Some(grade),
                    Err(message) => problems.add(&name, open + 1, message),
                }
            }
        },
    }
    let grade = grade_or_none.unwrap_or_else(no_evaluation);
    let stale = if grade.stale > 0 {
        format!(", 지난 정의의 실험 {}건은 세지 않음", grade.stale)
    } else {
        String::new()
    };
    println!("L{} {name} (실험 {}건{stale})", grade.level, grade.counted);
    grade.missing.iter().for_each(|m| println!("  다음 등급까지: {m}"));

    if let Some((open, close, line)) = block
        && sound
        && marker(line).is_some()
        && (grade.definition.is_some() || marker(line) == Some((None, None)))
    {
        let lines: Vec<&str> = text.lines().collect();
        if lines[open + 1..close].join("\n") != grade.block {
            if fix {
                let mut new: Vec<&str> = lines[..=open].to_vec();
                new.extend(grade.block.lines());
                new.extend(&lines[close..]);
                fs::write(&path, format!("{}\n", new.join("\n")))
                    .map_err(|e| files::text_error(&path, e))?;
                println!("  근거 블록을 새로 썼다");
                // 줄 번호가 바뀌었으니 다시 읽어 검사한다.
                return check_content(&name, &parse(&new.join("\n")), &grade, evidence, problems);
            }
            problems.add(
                &name,
                open + 1,
                "근거 블록이 근거와 다르다. `efg check --fix`로 새로 쓴다",
            );
        }
    }
    check_content(&name, &page, &grade, evidence, problems)
}

fn check_content(
    name: &str,
    page: &Page,
    grade: &Grade,
    evidence: &[Evidence],
    problems: &mut Problems,
) -> Result<(), String> {
    for (number, line) in &page.prose {
        for word in claims(line) {
            problems.add(
                name,
                number + 1,
                format!("\"{word}\": 등급, 비교, 추천은 efg가 쓰는 근거 블록에만 적는다"),
            );
        }
    }
    let headings: BTreeSet<&str> =
        page.prose.iter().filter_map(|(_, l)| l.trim_end().strip_prefix("## ")).collect();
    let no_eval = page.opens.len() == 1 && marker(&page.opens[0].1) == Some((None, None));
    if no_eval {
        let section = page.prose.iter().skip_while(|(_, l)| l.trim_end() != "## 출처").skip(1);
        let mut section = section.take_while(|(_, l)| !l.starts_with("## "));
        if !section.any(|(_, l)| l.contains("http://") || l.contains("https://")) {
            problems.add(name, 1, "평가가 없는 글에는 http 링크가 있는 `## 출처` 절이 있어야 한다");
        }
    }
    if name.starts_with("guide/recipes/") {
        if grade.level < 2 {
            problems.add(
                name,
                1,
                format!("recipes의 글은 L2 이상이어야 한다 (지금 L{})", grade.level),
            );
        }
        for heading in RECIPE_HEADINGS.iter().filter(|h| !headings.contains(*h)) {
            problems.add(name, 1, format!("`## {heading}` 제목이 없다"));
        }
    }

    for (number, body) in &page.fences {
        let code = normalize(body.iter().map(String::as_str));
        if code == "\n\n" {
            continue;
        }
        let candidates = grade.definition.as_ref().map_or(&[][..], |d| &d.candidates);
        let proven =
            candidates.iter().any(|c| grade.passing.contains(&c.id) && contains(&c.run, &code))
                || grade.sources.iter().any(|s| contains(s, &code));
        if proven {
            continue;
        }
        let failed = candidates.iter().find(|c| {
            contains(&c.run, &code)
                && evidence.iter().any(|e| {
                    e.experiment
                        .candidates
                        .iter()
                        .any(|r| r.id == c.id && r.status == Status::Failed)
                })
        });
        match failed {
            Some(c) => problems.add(name, number + 1, format!("실패한 명령을 싣고 있다 (후보 `{}`)", c.id)),
            None => problems.add(name, number + 1, "근거에 없는 코드 블록이다. 통과한 후보의 명령, 정의 파일, 실험의 원본 출력과 줄 단위로 같아야 한다"),
        }
    }
    Ok(())
}
