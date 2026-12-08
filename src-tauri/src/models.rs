use serde::{Deserialize, Serialize};

pub const PLATFORMS: [&str; 6] = ["Codeforces", "AtCoder", "洛谷", "牛客", "QOJ", "LeetCode"];
pub const ATTENDANCE: [&str; 4] = ["未登记", "到场", "缺席", "请假"];
pub const RESULTS: [&str; 3] = ["待核对", "已完成", "未完成"];

#[derive(Serialize)]
pub struct Member {
    pub student_no: String,
    pub name: String,
    pub cohort: String,
    pub active: bool,
}

#[derive(Deserialize)]
pub struct MemberInput {
    pub student_no: String,
    pub name: String,
    pub cohort: String,
    pub active: bool,
    pub reason: String,
}

#[derive(Serialize)]
pub struct Change {
    pub changed_at: String,
    pub detail: String,
}

#[derive(Serialize)]
pub struct Camp {
    pub id: i64,
    pub name: String,
    pub starts_on: String,
    pub ends_on: String,
    pub mode: String,
    pub attendance: bool,
    pub summary: String,
    pub archived: bool,
}

#[derive(Deserialize)]
pub struct CampInput {
    pub name: String,
    pub starts_on: String,
    pub ends_on: String,
    pub mode: String,
    pub attendance: bool,
    pub student_nos: Vec<String>,
}

#[derive(Serialize)]
pub struct CampMember {
    pub student_no: String,
    pub name: String,
    pub cohort: String,
    pub present: i64,
    pub absent: i64,
    pub leave: i64,
    pub unknown: i64,
}

#[derive(Serialize)]
pub struct Session {
    pub id: i64,
    pub day: String,
    pub title: String,
    pub cohort: String,
    pub requirement: String,
    pub camp_id: Option<i64>,
    pub attendance_enabled: bool,
}

#[derive(Deserialize)]
pub struct SessionInput {
    pub day: String,
    pub title: String,
    pub cohort: String,
    pub requirement: String,
    pub camp_id: Option<i64>,
}

#[derive(Serialize)]
pub struct SessionMember {
    pub student_no: String,
    pub name: String,
    pub cohort: String,
    pub attendance: String,
    pub result: String,
    pub score: String,
    pub follow_up: String,
}

#[derive(Deserialize)]
pub struct SessionResult {
    pub student_no: String,
    pub attendance: String,
    pub result: String,
    pub score: String,
    pub follow_up: String,
}

#[derive(Serialize)]
pub struct RecruitmentRound {
    pub id: i64,
    pub name: String,
    pub day: String,
}

#[derive(Serialize)]
pub struct Application {
    pub id: i64,
    pub student_no: String,
    pub name: String,
    pub cohort: String,
    pub outcome: String,
}

#[derive(Clone, Serialize)]
pub struct RosterRow {
    pub student_no: String,
    pub name: String,
    pub cohort: String,
}

#[derive(Serialize)]
pub struct RosterPreview {
    pub added: usize,
    pub skipped: usize,
    pub sample: Vec<RosterRow>,
}

#[derive(Serialize)]
pub struct Account {
    pub platform: String,
    pub handle: String,
    pub active: bool,
    pub snapshots: Vec<Snapshot>,
}

#[derive(Serialize)]
pub struct Snapshot {
    pub collected_at: String,
    pub starts_on: Option<String>,
    pub ends_on: Option<String>,
    pub coverage: String,
    pub note: String,
    pub problem_count: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotInput {
    pub schema_version: i64,
    pub platform: String,
    pub handle: String,
    pub collected_at: String,
    pub starts_on: Option<String>,
    pub ends_on: Option<String>,
    pub coverage: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub problems: Vec<ProblemInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProblemInput {
    pub problem_id: String,
    pub title: String,
    pub day: Option<String>,
}
