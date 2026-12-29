//! 실험 한 건 안에서의 비교. 결과는 저장하지 않고 매번 계산한다.

use crate::def::Definition;
use crate::record::{CandidateRecord, Experiment, Round, Status, Trial};
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLES: usize = 10;
const MIN_TIME_MS: f64 = 20.0;

pub const TIMED_METRICS: [&str; 3] = ["wall", "cpu", "peak_memory"];

pub enum Verdict {
    Nobody,
    Single(String),
    /// wins/samples는 가장 적게 이긴 상대와의 짝 수다.
    Winner {
        id: String,
        value: f64,
        next: String,
        next_value: f64,
        wins: usize,
        samples: usize,
    },
    /// pass_rate에서 다른 모두보다 정답률이 높은 후보
    Higher(String),
    TooFew,
    TooShort,
    Unclear {
        best: String,
        value: f64,
        rivals: Vec<String>,
    },
}

impl Verdict {
    pub fn winner(&self) -> Option<&str> {
        match self {
            Verdict::Winner { id, .. } | Verdict::Higher(id) => Some(id),
            _ => None,
        }
    }
}

/// (케이스, 판 또는 시행 번호) → 값. 같은 열쇠끼리 짝이다.
pub type Samples = BTreeMap<(String, u32), f64>;

/// 낮을수록 좋은 항목. 시간을 재는 판이 없으면 후보가 보고한 값도 견준다.
pub fn paired_metrics(definition: &Definition) -> Vec<&str> {
    let wanted = |n: &&str| match definition.protocol.rounds {
        0 => !["correct", "pass_rate"].contains(n),
        _ => TIMED_METRICS.contains(n),
    };
    definition.metrics.iter().map(|m| m.name.as_str()).filter(wanted).collect()
}

pub fn metric_value(metric: &str, wall_ms: f64, cpu_ms: f64, peak_memory_bytes: u64) -> f64 {
    match metric {
        "wall" => wall_ms,
        "cpu" => cpu_ms,
        _ => peak_memory_bytes as f64,
    }
}

/// 본 판(1판부터)의 값. 0판은 몸풀기라 쓰지 않는다.
pub fn rounds(candidate: &CandidateRecord, case: &str, metric: &str) -> Samples {
    let value = |r: &Round| metric_value(metric, r.wall_ms, r.cpu_ms, r.peak_memory_bytes);
    candidate
        .rounds
        .iter()
        .filter(|r| r.case == case && r.round > 0)
        .map(|r| ((r.case.clone(), r.round), value(r)))
        .collect()
}

/// 맞게 답한 시행의 값. case가 없으면 모든 케이스를 합친다.
pub fn correct_trials(candidate: &CandidateRecord, case: Option<&str>, metric: &str) -> Samples {
    let value = |t: &Trial| {
        if TIMED_METRICS.contains(&metric) {
            Some(metric_value(metric, t.wall_ms, t.cpu_ms, t.peak_memory_bytes))
        } else {
            t.reported.as_ref()?.get(metric)?.as_f64()
        }
    };
    let wanted = candidate.trials.iter().filter(|t| t.pass && case.is_none_or(|c| t.case == c));
    wanted.filter_map(|t| Some(((t.case.clone(), t.trial), value(t)?))).collect()
}

pub fn median(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut sorted: Vec<f64> = values.into_iter().collect();
    sorted.sort_by(f64::total_cmp);
    match sorted.len() {
        0 => f64::NAN,
        n => (sorted[(n - 1) / 2] + sorted[n / 2]) / 2.0,
    }
}

fn too_short(metric: &str, value: f64) -> bool {
    (metric == "wall" || metric == "cpu") && value < MIN_TIME_MS
}

/// n개의 짝에서 w번 이긴 것의 양측 부호 검정. 비긴 것은 진 것으로 센다.
pub fn sign_p(n: usize, w: usize) -> f64 {
    let (mut term, mut sum) = (0.5f64.powi(n as i32), 0.0);
    for i in 0..=n - w {
        sum += term;
        term *= (n - i) as f64 / (i + 1) as f64;
    }
    (2.0 * sum).min(1.0)
}

/// 문장의 중앙값, 순위, 전적, L3 판정이 모두 쓰는 값. 남은 후보 모두에게 값이 있는 (케이스, 번호)만 남긴다.
/// case가 있으면 그 케이스의 시간 재는 판(통과한 후보만), 없으면 모든 케이스의 맞은 시행이다.
fn compared<'a>(
    candidates: &'a [CandidateRecord],
    floor: f64,
    case: Option<&str>,
    metric: &str,
    allowed: &BTreeSet<String>,
) -> Vec<(&'a str, Vec<f64>)> {
    let all: Vec<(&str, Samples)> = candidates
        .iter()
        .filter_map(|c| {
            let values = match case {
                None => correct_trials(c, None, metric),
                Some(case) if c.status == Status::Passed && allowed.contains(&c.id) => {
                    rounds(c, case, metric)
                }
                Some(_) => return None,
            };
            (!values.is_empty()).then_some((c.id.as_str(), values))
        })
        .collect();
    let mut keys: Vec<_> = all.first().map_or_else(Vec::new, |f| f.1.keys().collect());
    keys.retain(|key| all.iter().all(|(_, values)| values.contains_key(*key)));
    // 바닥값 이하의 메모리는 상한일 뿐이라 바닥값으로 올린다. 그런 값끼리는 비긴다.
    all.iter()
        .map(|(id, values)| (*id, keys.iter().map(|&k| values[k].max(floor)).collect()))
        .collect()
}

/// 메모리가 아니면 바닥값이 없다.
fn floor_of(experiment: &Experiment, metric: &str) -> f64 {
    match metric {
        "peak_memory" => experiment.environment.memory_floor_bytes as f64,
        _ => f64::NEG_INFINITY,
    }
}

fn median_of(values: &[f64]) -> f64 {
    median(values.iter().copied())
}

/// 두 중앙값이 모두 바닥값이면 잰 것이 아니다.
fn comparable(metric: &str, floor: f64, a: &[f64], b: &[f64]) -> bool {
    let (x, y) = (median_of(a), median_of(b));
    a.len() >= MIN_SAMPLES && !too_short(metric, x) && !too_short(metric, y) && x.max(y) > floor
}

/// a가 b를 이기면 (이긴 횟수, 짝 수)
fn beats(metric: &str, floor: f64, a: &[f64], b: &[f64]) -> Option<(usize, usize)> {
    let (wins, n) = (a.iter().zip(b).filter(|(x, y)| x < y).count(), a.len());
    (comparable(metric, floor, a, b) && wins * 2 > n && sign_p(n, wins) < 0.01).then_some((wins, n))
}

fn best_of(metric: &str, floor: f64, mut entries: Vec<(&str, Vec<f64>)>) -> Verdict {
    entries.sort_by(|a, b| median_of(&a.1).total_cmp(&median_of(&b.1)));
    match &entries[..] {
        [] => return Verdict::Nobody,
        [only] => return Verdict::Single(only.0.into()),
        [first, ..] if first.1.len() < MIN_SAMPLES => return Verdict::TooFew,
        _ => {}
    }
    for (id, values) in &entries {
        let others = entries.iter().filter(|(other, _)| other != id);
        let duels: Option<Vec<(usize, usize)>> =
            others.clone().map(|(_, b)| beats(metric, floor, values, b)).collect();
        // 가장 아슬아슬했던 상대의 전적을 적는다.
        if let Some(&(wins, n)) = duels.as_ref().and_then(|d| d.iter().min_by_key(|d| d.0))
            && let Some(next) = others.clone().next()
        {
            return Verdict::Winner {
                id: (*id).into(),
                value: median_of(values),
                next: next.0.into(),
                next_value: median_of(&next.1),
                wins,
                samples: n,
            };
        }
    }
    let best = &entries[0];
    if too_short(metric, median_of(&best.1)) {
        Verdict::TooShort
    } else {
        let rivals = entries[1..]
            .iter()
            .filter(|r| beats(metric, floor, &best.1, &r.1).is_none())
            .map(|r| r.0.into())
            .collect();
        Verdict::Unclear { best: best.0.into(), value: median_of(&best.1), rivals }
    }
}

/// 시간을 재는 판이 없으면(case 없음) 맞게 답한 시행끼리라 탈락한 후보도 견준다.
pub fn compare(
    experiment: &Experiment,
    case: Option<&str>,
    metric: &str,
    allowed: &BTreeSet<String>,
) -> Verdict {
    let floor = floor_of(experiment, metric);
    best_of(metric, floor, compared(&experiment.candidates, floor, case, metric, allowed))
}

/// 모든 케이스를 합친 (통과 수, 시행 수)
pub fn pass_counts(candidate: &CandidateRecord) -> (u64, u64) {
    (candidate.trials.iter().filter(|t| t.pass).count() as u64, candidate.trials.len() as u64)
}

fn higher_rate(a: (u64, u64), b: (u64, u64)) -> bool {
    let enough = a.1 >= MIN_SAMPLES as u64 && b.1 >= MIN_SAMPLES as u64;
    enough && a.0 * b.1 > b.0 * a.1 && fisher(a.0, a.1, b.0, b.1) < 0.05
}

pub fn pass_rate(experiment: &Experiment, allowed: &BTreeSet<String>) -> Verdict {
    let mut entries: Vec<(&str, (u64, u64), bool)> = experiment
        .candidates
        .iter()
        .filter(|c| c.status != Status::Unavailable)
        .map(|c| {
            (c.id.as_str(), pass_counts(c), c.status == Status::Passed && allowed.contains(&c.id))
        })
        .collect();
    let rate = |e: &(&str, (u64, u64), bool)| e.1.0 as f64 / e.1.1.max(1) as f64;
    // 통과한 후보를 앞에, 그 안에서는 통과율이 높은 순서
    entries.sort_by(|a, b| b.2.cmp(&a.2).then(rate(b).total_cmp(&rate(a))));
    match &entries[..] {
        [] | [(_, _, false), ..] => Verdict::Nobody,
        [only] => Verdict::Single(only.0.into()),
        [best, rest @ ..] => {
            if entries.iter().any(|e| (e.1.1 as usize) < MIN_SAMPLES) {
                return Verdict::TooFew;
            }
            let rivals: Vec<String> =
                rest.iter().filter(|r| !higher_rate(best.1, r.1)).map(|r| r.0.into()).collect();
            if rivals.is_empty() {
                Verdict::Higher(best.0.into())
            } else {
                Verdict::Unclear { best: best.0.into(), value: rate(best), rivals }
            }
        }
    }
}

/// page의 후보와 다른 후보 사이에 실제로 잰 비교가 있는가. L3의 조건이다.
/// allowed는 문장을 쓸 때와 같은 집합이다.
pub fn measured(
    definition: &Definition,
    experiment: &Experiment,
    allowed: &BTreeSet<String>,
    page: &BTreeSet<String>,
) -> bool {
    let ran = experiment.candidates.iter().filter(|c| pass_counts(c).1 >= MIN_SAMPLES as u64);
    let by_rate = definition.lists("pass_rate")
        && ran.clone().count() >= 2
        && ran.clone().any(|c| page.contains(&c.id));
    let timed = definition.cases.iter().filter(|c| c.timed).map(|c| Some(c.id.as_str()));
    let cases: Vec<Option<&str>> =
        if definition.protocol.rounds == 0 { vec![None] } else { timed.collect() };
    by_rate
        || paired_metrics(definition).into_iter().any(|metric| {
            let floor = floor_of(experiment, metric);
            cases.iter().any(|&case| {
                let set = compared(&experiment.candidates, floor, case, metric, allowed);
                set.iter().filter(|a| page.contains(a.0)).any(|a| {
                    set.iter().any(|b| b.0 != a.0 && comparable(metric, floor, &a.1, &b.1))
                })
            })
        })
}

/// 2x2 표의 양측 Fisher 정확 검정. a/an 과 b/bn 은 통과 수와 시행 수.
pub fn fisher(a: u64, an: u64, b: u64, bn: u64) -> f64 {
    let ln_factorial = |n: u64| (2..=n).map(|i| (i as f64).ln()).sum::<f64>();
    let ln_choose = |n: u64, k: u64| ln_factorial(n) - ln_factorial(k) - ln_factorial(n - k);
    let passed = a + b;
    let probability =
        |x: u64| (ln_choose(an, x) + ln_choose(bn, passed - x) - ln_choose(an + bn, passed)).exp();
    let observed = probability(a);
    let total: f64 = (passed.saturating_sub(bn)..=passed.min(an))
        .map(probability)
        .filter(|&p| p <= observed * (1.0 + 1e-7))
        .sum();
    total.min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sign_test_values() {
        for (n, w, p) in [
            (10, 10, 0.001_953_125),
            (10, 9, 0.021_484_375),
            (15, 13, 0.007_385_253_906_25),
            (15, 12, 0.035_156_25),
        ] {
            assert!((sign_p(n, w) - p).abs() < 1e-12, "{w}/{n}");
        }
        assert_eq!(sign_p(10, 0), 1.0);
    }

    #[test]
    fn memory_at_the_floor_is_not_measured() {
        let verdict = |a: u64, b: [usize; 2]| {
            let both = [("a", [a; 2]), ("b", b.map(|v| v as u64))].map(|(id, v)| -> CandidateRecord {
                let round = |n: usize| json!({"case": "a", "round": n, "correct": true, "exit_code": 0,
                    "timed_out": false, "wall_ms": 0, "cpu_ms": 0, "peak_memory_bytes": v[n % 2]});
                serde_json::from_value(json!({"id": id, "tools": [], "command": "", "trials": [],
                    "status": "passed", "reasons": [], "rounds": (1..=10).map(round).collect::<Vec<_>>()}))
                .unwrap()
            });
            let allowed = ["a", "b"].map(String::from).into();
            let set = compared(&both, 3000.0, Some("a"), "peak_memory", &allowed);
            let measured = comparable("peak_memory", 3000.0, &set[0].1, &set[1].1);
            (best_of("peak_memory", 3000.0, set).winner().map(String::from), measured)
        };
        assert_eq!(verdict(1000, [2000, 2000]), (None, false));
        assert_eq!(verdict(1000, [5000, 5000]), (Some("a".into()), true));
        // 바닥값 아래에서 앞선 판은 이긴 판이 아니다.
        assert_eq!(verdict(1000, [2000, 5000]), (None, true));
    }

    #[test]
    fn fisher_matches_independent_values() {
        // 따로 계산한 값: Python의 fractions와 math.comb로 확률을 정확한 분수로 더했다.
        assert!((fisher(15, 15, 8, 15) - 0.006_321_839_080_46).abs() < 1e-9);
        assert!((fisher(5, 5, 3, 5) - 0.444_444_444_444_44).abs() < 1e-9);
    }
}
