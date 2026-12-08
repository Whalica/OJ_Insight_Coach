use crate::models::{ProblemInput, SnapshotInput};
use chrono::{DateTime, Days, FixedOffset, Utc};
use serde::Deserialize;
use std::{collections::BTreeMap, time::Duration};

#[derive(Deserialize)]
struct CfResponse {
    status: String,
    result: Option<Vec<CfSubmission>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfSubmission {
    creation_time_seconds: i64,
    verdict: Option<String>,
    problem: CfProblem,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfProblem {
    contest_id: Option<i64>,
    index: String,
    name: String,
}

#[derive(Deserialize)]
struct AtCoderSubmission {
    epoch_second: i64,
    problem_id: String,
    result: String,
}

fn local_day(epoch: i64) -> Option<String> {
    let tz = FixedOffset::east_opt(8 * 3600)?;
    Some(
        DateTime::from_timestamp(epoch, 0)?
            .with_timezone(&tz)
            .date_naive()
            .to_string(),
    )
}

fn remember(problems: &mut BTreeMap<String, ProblemInput>, id: String, title: String, epoch: i64) {
    let day = local_day(epoch);
    if let Some(previous) = problems.get_mut(&id) {
        if day.is_some() && (previous.day.is_none() || day < previous.day) {
            previous.day = day;
        }
    } else {
        problems.insert(
            id.clone(),
            ProblemInput {
                problem_id: id,
                title,
                day,
            },
        );
    }
}

pub async fn public_snapshot(platform: String, handle: String) -> Result<SnapshotInput, String> {
    let offset = FixedOffset::east_opt(8 * 3600).unwrap();
    let now = Utc::now();
    let today = now.with_timezone(&offset).date_naive();
    let start = today
        .checked_sub_days(Days::new(29))
        .ok_or("无效日期范围。")?;
    let epoch = start
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_local_timezone(offset)
        .single()
        .unwrap()
        .timestamp();
    let client = reqwest::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(18))
        .user_agent("OJInsightCoach/0.1")
        .build()
        .map_err(|_| "无法创建网络连接。")?;
    let mut problems = BTreeMap::new();
    let note = match platform.as_str() {
        "Codeforces" => {
            let data: CfResponse = client
                .get("https://codeforces.com/api/user.status")
                .query(&[
                    ("handle", handle.as_str()),
                    ("from", "1"),
                    ("count", "1000"),
                ])
                .send()
                .await
                .map_err(|_| "Codeforces 请求失败。")?
                .error_for_status()
                .map_err(|_| "Codeforces 暂不可用。")?
                .json()
                .await
                .map_err(|_| "无法解析 Codeforces 返回结果。")?;
            let submissions = data
                .result
                .filter(|_| data.status == "OK")
                .ok_or("Codeforces 未返回公开提交。")?;
            for row in submissions {
                if row.creation_time_seconds < epoch || row.verdict.as_deref() != Some("OK") {
                    continue;
                }
                if let Some(contest) = row.problem.contest_id {
                    remember(
                        &mut problems,
                        format!("{contest}{}", row.problem.index),
                        row.problem.name,
                        row.creation_time_seconds,
                    );
                }
            }
            "Codeforces 公开 API，最近最多 1000 条提交；私有记录不在公开来源内。"
        }
        "AtCoder" => {
            let submissions: Vec<AtCoderSubmission> = client
                .get("https://kenkoooo.com/atcoder/atcoder-api/v3/user/submissions")
                .query(&[
                    ("user", handle.as_str()),
                    ("from_second", &epoch.to_string()),
                ])
                .send()
                .await
                .map_err(|_| "AtCoder Problems 请求失败。")?
                .error_for_status()
                .map_err(|_| "AtCoder Problems 暂不可用。")?
                .json()
                .await
                .map_err(|_| "无法解析 AtCoder Problems 返回结果。")?;
            for row in submissions {
                if row.epoch_second >= epoch && row.result == "AC" {
                    remember(
                        &mut problems,
                        row.problem_id.clone(),
                        row.problem_id,
                        row.epoch_second,
                    );
                }
            }
            "AtCoder Problems 公开快照，可能存在延迟与返回条数限制。"
        }
        _ => return Err("该平台使用无凭据训练快照导入。".into()),
    };
    Ok(SnapshotInput {
        schema_version: 1,
        platform,
        handle,
        collected_at: now.to_rfc3339(),
        starts_on: Some(start.to_string()),
        ends_on: Some(today.to_string()),
        coverage: "部分".into(),
        note: note.into(),
        problems: problems.into_values().collect(),
    })
}
