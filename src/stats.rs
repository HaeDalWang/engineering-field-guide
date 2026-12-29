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
    /// wins/samples는 가장 적게 이긴 상대와의 짝 수다. pass_rate에서는 쓰지 않는다.
    Winner {
        id: String,
        value: f64,
        next: String,
        next_value: f64,
        wins: usize,
        samples: usize,
    },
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
            Verdict::Winner { id, .. } => Some(id),
            _ => None,
        }
    }
}

/// (케이스, 판 또는 시행 번호) → 값. 같은 열쇠끼리 짝이다.
pub type Samples = BTreeMap<(String, u32), f64>;

/// 낮을수록 좋은 항목. 시간을 재는 판이 없으면 후보가 보고한 값도 견준다.
pub fn paired_metrics(definition: &Definition) -> Vec<&str> {
    let names = definition.metrics.iter().map(|m| m.name.as_str());
    let by_rounds = definition.protocol.rounds > 0;
    names
        .filter(|n| {
            if by_rounds {
                TIMED_METRICS.contains(n)
            } else {
                !["correct", "pass_rate"].contains(n)
            }
        })
        .collect()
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

fn median_of(samples: &Samples) -> f64 {
    median(samples.values().copied())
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

/// 같은 열쇠끼리 (a가 낮은 횟수, 짝 수, 짝만 모은 두 중앙값이 비교할 만한가)
fn pairs(metric: &str, a: &Samples, b: &Samples) -> (usize, usize, bool) {
    let shared: Vec<(f64, f64)> =
        a.iter().filter_map(|(key, &x)| Some((x, *b.get(key)?))).collect();
    let wins = shared.iter().filter(|(x, y)| x < y).count();
    let long_enough = !too_short(metric, median(shared.iter().map(|p| p.0)))
        && !too_short(metric, median(shared.iter().map(|p| p.1)));
    (wins, shared.len(), shared.len() >= MIN_SAMPLES && long_enough)
}

/// a가 b를 이기면 (이긴 횟수, 짝 수)
fn beats(metric: &str, a: &Samples, b: &Samples) -> Option<(usize, usize)> {
    let (wins, n, comparable) = pairs(metric, a, b);
    (comparable && wins * 2 > n && sign_p(n, wins) < 0.01).then_some((wins, n))
}

fn best_of(metric: &str, mut entries: Vec<(&str, Samples)>) -> Verdict {
    entries.sort_by(|a, b| median_of(&a.1).total_cmp(&median_of(&b.1)));
    match &entries[..] {
        [] => return Verdict::Nobody,
        [only] => return Verdict::Single(only.0.into()),
        _ => {}
    }
    for (id, samples) in &entries {
        let others = entries.iter().filter(|(other, _)| other != id);
        let duels: Option<Vec<(usize, usize)>> =
            others.clone().map(|(_, b)| beats(metric, samples, b)).collect();
        // 가장 아슬아슬했던 상대의 전적을 적는다.
        if let Some(&(wins, n)) =
            duels.as_ref().and_then(|d| d.iter().min_by(|a, b| (a.0 * b.1).cmp(&(b.0 * a.1))))
            && let Some(next) = others.clone().next()
        {
            return Verdict::Winner {
                id: (*id).into(),
                value: median_of(samples),
                next: next.0.into(),
                next_value: median_of(&next.1),
                wins,
                samples: n,
            };
        }
    }
    let best = &entries[0];
    if entries.iter().all(|e| e.1.len() < MIN_SAMPLES) {
        Verdict::TooFew
    } else if too_short(metric, median_of(&best.1)) {
        Verdict::TooShort
    } else {
        let rivals = entries[1..]
            .iter()
            .filter(|r| beats(metric, &best.1, &r.1).is_none())
            .map(|r| r.0.into())
            .collect();
        Verdict::Unclear { best: best.0.into(), value: median_of(&best.1), rivals }
    }
}

pub fn timed(
    experiment: &Experiment,
    case: &str,
    metric: &str,
    allowed: &BTreeSet<String>,
) -> Verdict {
    let passed = experiment
        .candidates
        .iter()
        .filter(|c| c.status == Status::Passed && allowed.contains(&c.id));
    best_of(metric, passed.map(|c| (c.id.as_str(), rounds(c, case, metric))).collect())
}

/// 시간을 재는 판이 없을 때: 양쪽 다 맞게 답한 시행끼리 견준다. 틀린 답은 짝에서 빠지므로 탈락한 후보도 견준다.
pub fn pooled(experiment: &Experiment, metric: &str) -> Verdict {
    let entries =
        experiment.candidates.iter().map(|c| (c.id.as_str(), correct_trials(c, None, metric)));
    best_of(metric, entries.filter(|(_, samples)| !samples.is_empty()).collect())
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
                let (next, next_value) = (rest[0].0.into(), rate(&rest[0]));
                Verdict::Winner {
                    id: best.0.into(),
                    value: rate(best),
                    next,
                    next_value,
                    wins: 0,
                    samples: 0,
                }
            } else {
                Verdict::Unclear { best: best.0.into(), value: rate(best), rivals }
            }
        }
    }
}

/// page의 후보와 다른 후보 사이에 실제로 잰 비교가 있는가. L3의 조건이다.
pub fn measured(definition: &Definition, experiment: &Experiment, page: &BTreeSet<String>) -> bool {
    let mine = experiment
        .candidates
        .iter()
        .filter(|c| page.contains(&c.id) && c.status != Status::Unavailable);
    mine.into_iter().any(|a| {
        experiment
            .candidates
            .iter()
            .filter(|b| b.id != a.id && b.status != Status::Unavailable)
            .any(|b| {
                let by_rate = definition.lists("pass_rate")
                    && pass_counts(a).1 >= MIN_SAMPLES as u64
                    && pass_counts(b).1 >= MIN_SAMPLES as u64;
                let by_value = paired_metrics(definition).into_iter().any(|metric| {
                    let comparable = |x: Samples, y: Samples| pairs(metric, &x, &y).2;
                    if definition.protocol.rounds == 0 {
                        return comparable(
                            correct_trials(a, None, metric),
                            correct_trials(b, None, metric),
                        );
                    }
                    let mut timed = definition.cases.iter().filter(|c| c.timed);
                    a.status == Status::Passed
                        && b.status == Status::Passed
                        && timed.any(|case| {
                            comparable(rounds(a, &case.id, metric), rounds(b, &case.id, metric))
                        })
                });
                by_rate || by_value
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
    fn fisher_matches_independent_values() {
        // 따로 계산한 값: Python의 fractions와 math.comb로 확률을 정확한 분수로 더했다.
        assert!((fisher(15, 15, 8, 15) - 0.006_321_839_080_46).abs() < 1e-9);
        assert!((fisher(5, 5, 3, 5) - 0.444_444_444_444_44).abs() < 1e-9);
    }
}
