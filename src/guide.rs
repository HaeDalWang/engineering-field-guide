//! guide/ 의 글이 테스트 기록과 맞는지 본다.

use crate::agent;
use crate::check::Problems;
use crate::def::{self, Definition};
use crate::files;
use crate::record::{Experiment, Status};
use crate::report;
use crate::stats;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const LEVELS: [&str; 4] = [
    "직접 실행해 보지 않고 문서만 보고 정리했습니다.",
    "직접 실행해 보니 정답이 나왔습니다.",
    "통과 기준을 정해 놓고 케이스마다 3번 이상 실행했고, 모든 케이스가 통과했습니다.",
    "결과를 보기 전에 통과 기준을 커밋했고, 모든 케이스가 통과했으며, 다른 방법과 같은 조건에서 10번 이상 실행해 비교했습니다.",
];
// 쉼표나 공백으로 나눈 목록
const RECIPE_HEADINGS: &str =
    "문제,준비,입력,실행 방법,결과 예시,결과 확인,이렇게 하면 틀립니다,한계,테스트 결과";
const KOREAN_CLAIMS: &str = "빠르 빠른 빠를 빠름 빠릅 빨라 빨랐 빨리 \
    느리 느린 느릴 느림 느립 느려 느렸 최고 최적 추천 권장 우수 효율적";
const WHOLE_WORDS: &str =
    "l0 l1 l2 l3 faster fastest slower slowest better best superior outperform recommend efficient";

#[derive(Default)]
struct Page {
    /// 여는 표시의 줄 번호와 내용, 닫는 표시의 줄 번호 (0부터)
    opens: Vec<(usize, String)>,
    closes: Vec<usize>,
    /// (여는 줄 번호, 내용)
    fences: Vec<(usize, Vec<String>)>,
    /// 테스트 결과 블록, 코드 블록 밖의 줄
    prose: Vec<(usize, String)>,
    /// 코드를 적은 모양이 틀린 줄
    misplaced: Vec<(usize, &'static str)>,
}

/// ``` 또는 ~~~ 로 시작하면 그 표시.
fn fence_mark(line: &str) -> Option<&str> {
    let mark = line.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let length = line.chars().take_while(|c| *c == mark).count();
    // ```a``` 처럼 뒤에 백틱이 또 있으면 코드 블록이 아니라 글 속 코드다.
    (length >= 3 && !(mark == '`' && line[length..].contains('`'))).then(|| &line[..length])
}

/// 코드 블록은 줄 맨 앞에서 열고 닫는 것만 받는다.
fn parse(text: &str) -> Page {
    let mut page = Page::default();
    let mut open: Option<&str> = None;
    let (mut in_block, mut gap) = (false, true);
    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        // 빈 줄이나 제목 바로 뒤의 들여 쓴 줄은 화면에서 코드 블록이 된다.
        let after_gap = std::mem::replace(&mut gap, trimmed.is_empty() || line.starts_with('#'));
        if let Some(mark) = open {
            let end = line.trim_end();
            if end.starts_with(mark) && end.chars().all(|c| mark.starts_with(c)) {
                (open, gap) = (None, true);
            } else if let Some((_, body)) = page.fences.last_mut() {
                body.push(line.to_string());
            }
        } else if trimmed == "<!-- /efg -->" {
            page.closes.push(number);
            (in_block, gap) = (false, true);
        } else if trimmed.starts_with("<!-- efg") {
            page.opens.push((number, trimmed.to_string()));
            in_block = true;
        } else if !in_block {
            if let Some(mark) = fence_mark(line) {
                open = Some(mark);
                page.fences.push((number, Vec::new()));
                continue;
            }
            // 인용문이나 목록 안에서 여는 코드 블록
            let bare =
                line.trim_start_matches(|c: char| c.is_ascii_digit() || " \t>-*+.)".contains(c));
            if fence_mark(bare).is_some() {
                page.misplaced.push((number, "코드 블록은 줄 맨 앞에서 ```로 시작해야 합니다"));
            } else if after_gap
                && !trimmed.is_empty()
                && (line.starts_with("    ") || line.starts_with('\t'))
            {
                page.misplaced.push((
                    number,
                    "들여쓰기로 만든 코드 블록은 쓸 수 없습니다. ```로 감싸야 합니다",
                ));
            }
            page.prose.push((number, line.to_string()));
        }
    }
    page
}

/// 글 속 코드(`...`)와 링크 주소를 뺀다.
fn plain(line: &str) -> String {
    let parts: Vec<&str> = line.split('`').collect();
    // 짝 없는 백틱은 화면에 글자로 남으므로 그 줄은 통째로 본다.
    let text = if parts.len() % 2 == 1 {
        parts.into_iter().step_by(2).collect::<Vec<_>>().join(" ")
    } else {
        line.to_string()
    };
    text.split_whitespace().filter(|w| !w.starts_with("http")).collect::<Vec<_>>().join(" ")
}

fn claims(line: &str) -> Vec<String> {
    let text = plain(line).to_lowercase();
    let words: BTreeSet<&str> = text.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let whole = WHOLE_WORDS.split(' ').filter(|w| words.contains(w));
    let inside = KOREAN_CLAIMS.split(' ').filter(|w| text.contains(w));
    whole.chain(inside).map(String::from).collect()
}

/// 앞뒤 빈 줄과 줄 끝 공백을 없애고, 줄 단위로만 맞도록 앞뒤에 줄바꿈을 붙인다.
pub fn normalize<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    let lines: Vec<&str> = lines.map(str::trim_end).collect();
    let first = lines.iter().position(|l| !l.is_empty()).unwrap_or(lines.len());
    let last = lines.iter().rposition(|l| !l.is_empty()).map_or(first, |i| i + 1);
    format!("\n{}\n", lines[first..last].join("\n"))
}

pub fn contains(text: &str, code: &str) -> bool {
    normalize(text.lines()).contains(code)
}

#[derive(Default)]
struct Grade {
    level: usize,
    missing: Vec<String>,
    counted: usize,
    stale: usize,
    block: String,
    definition: Option<Definition>,
    passing: BTreeSet<String>,
    /// 어느 테스트 기록에서든 틀린 적이 있는 방법
    failed: BTreeSet<String>,
    /// 코드 블록이 있을 수 있는 곳: 정의 파일과 통과한 방법의 원본 출력
    sources: Vec<String>,
}

/// 테스트 정의, 지금 정의로 실행한 기록(오래된 것부터), 예전 정의로 실행한 기록 수
pub fn counting<'a>(
    root: &Path,
    evidence: &'a [Experiment],
    eval: &str,
) -> Result<(Definition, Vec<&'a Experiment>, usize), String> {
    let source = root.join("evals").join(eval);
    let path = source.join("eval.toml");
    let definition =
        def::parse(&fs::read_to_string(&path).map_err(|e| files::text_error(&path, e))?)?;
    let hash = files::definition_hash(&source)?;
    let (mut counted, stale): (Vec<&Experiment>, Vec<&Experiment>) = evidence
        .iter()
        .filter(|e| e.evaluation_id == eval)
        .partition(|e| e.definition_sha256 == hash);
    counted
        .sort_by(|a, b| (&a.started_at, &a.experiment_id).cmp(&(&b.started_at, &b.experiment_id)));
    Ok((definition, counted, stale.len()))
}

fn grade(
    root: &Path,
    evidence: &[Experiment],
    sound: bool,
    eval: &str,
    candidate: Option<&str>,
    depth: usize,
) -> Result<Grade, String> {
    let source = root.join("evals").join(eval);
    let (definition, counted, stale) = counting(root, evidence, eval)?;
    if let Some(id) = candidate
        && !definition.candidates.iter().any(|c| c.id == id)
    {
        return Err(format!("테스트 {eval}에 {id} 방법이 없습니다"));
    }
    let passing = report::passing(&definition, &counted);
    let mine: BTreeSet<String> =
        passing.iter().filter(|id| candidate.is_none_or(|c| c == id.as_str())).cloned().collect();

    let mut missing = Vec::new();
    let level = if !sound {
        missing.push("테스트 기록에 문제가 있어서 검증 단계를 계산하지 않았습니다. 아래 문제를 먼저 해결하세요".into());
        0
    } else if mine.is_empty() {
        missing.push(match candidate {
            _ if counted.is_empty() => {
                format!(
                    "L1: 지금 테스트 정의로 실행한 기록이 없습니다. `efg run {eval}` 명령을 실행하세요"
                )
            }
            Some(id) => format!("L1: {id} 방법이 모든 기록에서 통과해야 합니다"),
            None => "L1: 모든 기록에서 통과한 방법이 있어야 합니다".into(),
        });
        0
    } else {
        if definition.problem.is_none() {
            missing.push("L2: eval.toml에 [problem]이 있어야 합니다".into());
        }
        if definition.protocol.trials < 3 {
            missing.push("L2: protocol.trials가 3 이상이어야 합니다".into());
        }
        if !missing.is_empty() {
            1
        } else {
            let committed: Vec<_> = counted.iter().filter(|e| e.committed_before_run).collect();
            if committed.is_empty() {
                missing.push("L3: 테스트 정의를 커밋한 뒤에 실행한 기록이 있어야 합니다".into());
            }
            if definition.limitations.is_empty() {
                missing.push("L3: eval.toml에 limitations를 적어야 합니다".into());
            }
            let pool = if committed.is_empty() { counted.iter().collect() } else { committed };
            if !pool.iter().any(|e| stats::measured(&definition, e, &passing, &mine)) {
                missing.push("L3: 다른 방법과 10번 이상 실행해 비교한 기록이 있어야 합니다. eval.toml의 metrics에 시간(wall)을 넣고 rounds를 10 이상으로 하거나, 정답률(pass_rate)을 넣고 케이스 수 × trials를 10 이상으로 하세요".into());
            }
            if missing.is_empty() { 3 } else { 2 }
        }
    };

    let mut block = level_line(level, depth);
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
            // 틀린 방법의 출력은 글에 싣는 근거가 되지 않는다.
            let passed = |f: &&String| f.split('/').next().is_some_and(|id| passing.contains(id));
            for file in files::list(&raw)?.iter().filter(passed) {
                sources.push(read(&raw.join(file))?);
            }
        }
    }
    let failed = evidence
        .iter()
        .flat_map(|e| &e.candidates)
        .filter(|c| c.status == Status::Failed)
        .map(|c| c.id.clone())
        .collect();
    Ok(Grade {
        failed,
        level,
        missing,
        counted: counted.len(),
        stale,
        block,
        passing,
        sources,
        definition: Some(definition),
    })
}

/// 테스트 결과의 첫 줄. 링크는 글의 깊이를 따른다.
fn level_line(level: usize, depth: usize) -> String {
    format!(
        "**[검증 단계]({}README.md#검증-단계) L{level}** (최고 L3): {}",
        "../".repeat(depth),
        LEVELS[level]
    )
}

fn no_evaluation(depth: usize) -> Grade {
    Grade {
        missing: vec!["L1: 테스트를 정의하고 실행해야 합니다".into()],
        block: level_line(0, depth),
        ..Grade::default()
    }
}

#[derive(Default)]
struct Marker<'a> {
    eval: Option<&'a str>,
    candidate: Option<&'a str>,
    agent: Option<&'a str>,
}

fn attribute<'a>(word: &'a str, key: &str) -> Option<&'a str> {
    word.strip_prefix(key).filter(|v| def::is_id(v))
}

/// `<!-- efg [eval=이름 [candidate=방법] [agent=이름]] -->`
fn marker(line: &str) -> Option<Marker<'_>> {
    let inner = line.strip_prefix("<!-- efg")?.strip_suffix("-->")?;
    let words: Vec<&str> = inner.split_whitespace().collect();
    let [first, rest @ ..] = &words[..] else { return Some(Marker::default()) };
    let eval = Some(attribute(first, "eval=")?);
    match rest {
        [] => Some(Marker { eval, ..Marker::default() }),
        [word] if word.starts_with("candidate=") => {
            Some(Marker { eval, candidate: Some(attribute(word, "candidate=")?), agent: None })
        }
        [word] => Some(Marker { eval, candidate: None, agent: Some(attribute(word, "agent=")?) }),
        [candidate, agent] => Some(Marker {
            eval,
            candidate: Some(attribute(candidate, "candidate=")?),
            agent: Some(attribute(agent, "agent=")?),
        }),
        _ => None,
    }
}

pub fn check(
    root: &Path,
    evidence: &[Experiment],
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
    evidence: &[Experiment],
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
    let depth = name.matches('/').count();
    let mut grade_or_none = None;
    match block {
        None => problems.add(
            &name,
            page.opens.get(1).map_or(1, |o| o.0 + 1),
            "테스트 결과 자리(<!-- efg ... -->와 <!-- /efg -->)가 정확히 하나 있어야 합니다",
        ),
        Some((open, _, line)) => match marker(line) {
            None => problems.add(&name, open + 1, "테스트 결과 자리의 첫 줄을 읽지 못했습니다. `<!-- efg eval=이름 -->` 형식이어야 합니다"),
            Some(Marker { eval: None, .. }) => grade_or_none = Some(no_evaluation(depth)),
            Some(Marker { eval: Some(eval), candidate, .. }) => {
                match grade(root, evidence, sound, eval, candidate, depth) {
                    Ok(grade) => grade_or_none = Some(grade),
                    Err(message) => problems.add(&name, open + 1, message),
                }
            }
        },
    }
    let readable = grade_or_none.is_some();
    let mut grade = grade_or_none.unwrap_or_else(|| no_evaluation(depth));
    if let Some((open, close, line)) = block
        && readable
        && let Some(mark) = marker(line)
    {
        check_agent(
            root,
            evidence,
            sound,
            &name,
            (open, close),
            &text,
            &mark,
            &mut grade,
            problems,
        )?;
    }
    let stale = if grade.stale > 0 {
        format!(", 예전 테스트 정의로 실행한 {}건은 제외", grade.stale)
    } else {
        String::new()
    };
    println!("L{} {name} (테스트 기록 {}건{stale})", grade.level, grade.counted);
    grade.missing.iter().for_each(|m| println!("  다음 단계로 가려면: {m}"));

    if let Some((open, close, _)) = block
        && sound
        && readable
    {
        let lines: Vec<&str> = text.lines().collect();
        if lines[open + 1..close].join("\n") != grade.block {
            if fix {
                let mut new: Vec<&str> = lines[..=open].to_vec();
                new.extend(grade.block.lines());
                new.extend(&lines[close..]);
                fs::write(&path, format!("{}\n", new.join("\n")))
                    .map_err(|e| files::text_error(&path, e))?;
                println!("  테스트 결과를 새로 썼습니다");
                // 줄 번호가 바뀌었으니 다시 읽어 검사한다.
                return check_content(&name, &parse(&new.join("\n")), &grade, problems);
            }
            problems.add(
                &name,
                open + 1,
                "글의 테스트 결과가 테스트 기록과 다릅니다. `efg check --fix`를 실행하면 새로 씁니다",
            );
        }
    }
    check_content(&name, &page, &grade, problems)
}

/// 글이 AI 에이전트에게 도움이 되는지. 비교 결과는 grade.block 끝에 붙는다.
#[allow(clippy::too_many_arguments)]
fn check_agent(
    root: &Path,
    evidence: &[Experiment],
    sound: bool,
    name: &str,
    (open, close): (usize, usize),
    text: &str,
    mark: &Marker,
    grade: &mut Grade,
    problems: &mut Problems,
) -> Result<(), String> {
    let (Some(eval), Some(agent)) = (mark.eval, mark.agent) else {
        if name.starts_with("guide/recipes/") || name.starts_with("guide/skills/") {
            problems.add(name, open + 1, "AI 에이전트와 비교한 테스트가 없습니다. 표시에 `agent=테스트이름`을 붙이세요. 예: `<!-- efg eval=이름 agent=agent-이름 -->`");
        }
        return Ok(());
    };
    if name.starts_with("guide/recipes/") {
        let given = root.join("evals").join(agent).join("guide.md");
        // 테스트 결과 블록의 안쪽을 뺀 글이 에이전트에게 준 글이어야 한다.
        let page = text.lines().enumerate().filter(|(i, _)| *i <= open || *i >= close);
        let same = fs::read_to_string(&given).is_ok_and(|g| {
            without_attributes(g.lines()) == without_attributes(page.map(|(_, l)| l))
        });
        if !same {
            problems.add(name, open + 1, format!("evals/{agent}/guide.md가 이 글과 다릅니다. 이 글을 evals/{agent}/guide.md로 다시 복사하고 테스트를 다시 실행하세요"));
        }
    }
    if let Some(page) = name.strip_prefix("guide/skills/").and_then(|n| n.strip_suffix(".md")) {
        // 다른 스킬이 이긴 기록을 빌려 올 수 없게, 테스트한 스킬이 이 글의 스킬인지 본다.
        let real = |path: String| fs::canonicalize(root.join(path)).ok();
        let tested = real(format!("evals/{agent}/skill"));
        if tested.is_none() || tested != real(format!("skills/{page}")) {
            problems.add(name, open + 1, format!("이 글의 스킬을 테스트한 기록이 아닙니다. evals/{agent}/skill이 skills/{page} 폴더로 연결된 심볼릭 링크여야 합니다"));
        }
    }
    if !sound {
        return Ok(());
    }
    match agent::gate(root, evidence, agent, agent == eval, name.matches('/').count()) {
        Ok(gate) => {
            gate.problems.iter().for_each(|p| problems.add(name, open + 1, p));
            if let Some(section) = gate.section {
                grade.block = format!("{}\n\n{section}", grade.block);
            }
        }
        Err(message) => problems.add(name, open + 1, message),
    }
    Ok(())
}

/// 여는 표시의 속성을 뺀 줄들. 속성이 달라도 같은 글로 본다.
fn without_attributes<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    lines.map(|l| if l.trim().starts_with("<!-- efg") { "<!-- efg -->" } else { l }).collect()
}

fn check_content(
    name: &str,
    page: &Page,
    grade: &Grade,
    problems: &mut Problems,
) -> Result<(), String> {
    for (number, message) in &page.misplaced {
        problems.add(name, number + 1, message);
    }
    for (number, line) in &page.prose {
        for word in claims(line) {
            problems.add(
                name,
                number + 1,
                format!("\"{word}\": 검증 단계, 비교, 추천은 본문에 쓸 수 없습니다. 이 표현을 지우세요. efg가 채우는 테스트 결과에만 나옵니다"),
            );
        }
    }
    let headings: BTreeSet<&str> =
        page.prose.iter().filter_map(|(_, l)| l.trim_end().strip_prefix("## ")).collect();
    let no_eval =
        page.opens.len() == 1 && marker(&page.opens[0].1).is_some_and(|m| m.eval.is_none());
    if no_eval {
        let section = page.prose.iter().skip_while(|(_, l)| l.trim_end() != "## 출처").skip(1);
        let mut section = section.take_while(|(_, l)| !l.starts_with("## "));
        if !section.any(|(_, l)| l.contains("http://") || l.contains("https://")) {
            problems.add(
                name,
                1,
                "테스트가 없는 글에는 `## 출처` 아래에 http 링크가 있어야 합니다",
            );
        }
    }
    if name.starts_with("guide/recipes/") {
        if grade.level < 2 {
            problems.add(
                name,
                1,
                format!("guide/recipes/의 글은 L2 이상이어야 합니다 (지금 L{})", grade.level),
            );
        }
        for heading in RECIPE_HEADINGS.split(',').filter(|h| !headings.contains(h)) {
            problems.add(name, 1, format!("`## {heading}` 제목이 없습니다"));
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
        let failed =
            candidates.iter().find(|c| grade.failed.contains(&c.id) && contains(&c.run, &code));
        match failed {
            Some(c) => problems.add(name, number + 1, format!("코드 블록에 테스트에서 실패한 명령이 들어 있습니다 (방법 `{}`)", c.id)),
            None => problems.add(name, number + 1, "테스트하지 않은 코드 블록입니다. 통과한 명령, evals/의 파일, 테스트에서 나온 출력과 줄 단위로 같아야 합니다"),
        }
    }
    Ok(())
}
