//! result.json 의 모양.

use crate::def::{Metric, Protocol};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
pub struct Experiment {
    pub schema_version: u32,
    pub experiment_id: String,
    pub evaluation_id: String,
    pub started_at: String,
    pub ended_at: String,
    pub efg_version: String,
    pub definition_sha256: String,
    pub git_commit: Option<String>,
    pub committed_before_run: bool,
    pub environment: Environment,
    pub dataset: DatasetRecord,
    pub protocol: Protocol,
    pub metrics: Vec<Metric>,
    pub candidates: Vec<CandidateRecord>,
}

#[derive(Serialize, Deserialize)]
pub struct Environment {
    pub os_name: String,
    pub os_version: String,
    pub arch: String,
    pub cpu: String,
    pub cores: usize,
    pub memory_bytes: u64,
    /// Linux에서 자식의 최대 메모리는 실행기의 크기부터 시작한다. 이 값 이하는 상한일 뿐이다. macOS는 0.
    pub memory_floor_bytes: u64,
    pub container: bool,
    pub bash_version: String,
    pub load_average_1m: f64,
    pub env: BTreeMap<String, String>,
    pub pass_env: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct DatasetRecord {
    pub id: String,
    pub sha256: String,
    pub cases: Vec<CaseInput>,
}

#[derive(Serialize, Deserialize)]
pub struct CaseInput {
    pub case: String,
    pub input_sha256: String,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Passed,
    Failed,
    Unavailable,
}

#[derive(Serialize, Deserialize)]
pub struct CandidateRecord {
    pub id: String,
    pub tools: Vec<Tool>,
    pub command: String,
    pub status: Status,
    /// 틀린 테스트 케이스마다 하나. 실행하지 못했으면 없는 도구마다 하나.
    pub reasons: Vec<String>,
    pub trials: Vec<Trial>,
    pub rounds: Vec<Round>,
}

#[derive(Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub command: String,
    pub version: String,
}

#[derive(Serialize, Deserialize)]
pub struct Trial {
    pub case: String,
    pub trial: u32,
    pub pass: bool,
    pub exit_code: i32,
    pub timed_out: bool,
    pub wall_ms: f64,
    pub cpu_ms: f64,
    pub peak_memory_bytes: u64,
    pub expected: u64,
    pub missing: u64,
    pub extra: u64,
    pub reported: Option<BTreeMap<String, serde_json::Value>>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Serialize, Deserialize)]
pub struct Round {
    pub case: String,
    pub round: u32,
    pub correct: bool,
    pub exit_code: i32,
    pub timed_out: bool,
    pub wall_ms: f64,
    pub cpu_ms: f64,
    pub peak_memory_bytes: u64,
}

pub fn raw_path(candidate: &str, case: &str, run: &str, stream: &str) -> String {
    format!("raw/{candidate}/{case}.{run}.{stream}")
}
