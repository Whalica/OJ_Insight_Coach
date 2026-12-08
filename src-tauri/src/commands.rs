use crate::{
    competition,
    db::{self, AppResult},
    exchange,
    models::*,
    planning,
};
use chrono::{FixedOffset, Utc};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

pub struct Storage {
    pub path: PathBuf,
    pub db: Mutex<Connection>,
    pub network: tokio::sync::Mutex<()>,
}

fn using<T>(state: &Storage, f: impl FnOnce(&mut Connection) -> AppResult<T>) -> Result<T, String> {
    let mut connection = state.db.lock().map_err(|_| "本地数据连接不可用。")?;
    f(&mut connection).map_err(|error| match error.downcast_ref::<rusqlite::Error>() {
        Some(rusqlite::Error::SqliteFailure(code, _))
            if code.code == rusqlite::ErrorCode::ReadOnly =>
        {
            format!(
                "当前主档无法写入。请检查数据目录权限后重试。\n{}",
                state.path.display()
            )
        }
        _ => error.to_string(),
    })
}

fn blocking<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&Storage) -> Result<T, String>,
) -> Result<T, String> {
    f(&app.state::<Storage>())
}

#[tauri::command]
pub async fn sync_account(
    app: AppHandle,
    student_no: String,
    platform: String,
) -> Result<usize, String> {
    let state = app.state::<Storage>();
    let _slot = state
        .network
        .try_lock()
        .map_err(|_| "另一项公开数据同步正在进行。")?;
    let handle: String = using(&state, |db| {
        Ok(db.query_row("SELECT a.handle FROM platform_accounts a
        JOIN members m USING(student_no) WHERE a.student_no=?1 AND a.platform=?2 AND a.active=1 AND m.active=1",
        params![student_no,platform], |r| r.get(0)).map_err(|_| "当前成员没有可同步的在训账号。")?)
    })?;
    let result = crate::sync::public_snapshot(platform, handle).await;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    using(&state, |db| db::import_snapshot(db, &student_no, result?))
}

fn path_choice(choice: Option<FilePath>) -> Result<Option<PathBuf>, String> {
    choice
        .map(|p| p.into_path().map_err(|e| e.to_string()))
        .transpose()
}

fn protect_primary(state: &Storage, path: &Path) -> Result<(), String> {
    if path == state.path
        || matches!((path.canonicalize(), state.path.canonicalize()),
        (Ok(chosen), Ok(primary)) if chosen == primary)
    {
        return Err("请选择本地主档以外的文件。".into());
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Workspace {
    today: String,
    database_path: String,
    members: Vec<Member>,
    sessions: Vec<Session>,
    camps: Vec<Camp>,
    rounds: Vec<RecruitmentRound>,
    planning: planning::Planning,
    competition: competition::Competition,
}

#[tauri::command]
pub fn workspace(state: State<'_, Storage>) -> Result<Workspace, String> {
    using(&state, |db| {
        Ok(Workspace {
            today: Utc::now()
                .with_timezone(&FixedOffset::east_opt(8 * 3600).unwrap())
                .date_naive()
                .to_string(),
            database_path: state.path.display().to_string(),
            members: db::members(db)?,
            sessions: db::sessions(db)?,
            camps: db::camps(db)?,
            rounds: db::query(
                db,
                "SELECT id,name,day FROM recruitment_rounds ORDER BY day DESC,id DESC",
                [],
                |r| {
                    Ok(RecruitmentRound {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        day: r.get(2)?,
                    })
                },
            )?,
            planning: planning::workspace(db)?,
            competition: competition::workspace(db)?,
        })
    })
}

#[tauri::command]
pub fn save_team(state: State<'_, Storage>, team: competition::Team) -> Result<i64, String> {
    using(&state, |db| competition::save_team(db, team))
}

#[tauri::command]
pub fn team_members(
    state: State<'_, Storage>,
    id: i64,
) -> Result<Vec<competition::TeamMember>, String> {
    using(&state, |db| competition::team_members(db, id))
}

#[tauri::command]
pub fn change_team_roster(
    state: State<'_, Storage>,
    id: i64,
    day: String,
    student_nos: Vec<String>,
) -> Result<(), String> {
    using(&state, |db| {
        competition::change_roster(db, id, &day, student_nos)
    })
}

#[tauri::command]
pub fn save_event(state: State<'_, Storage>, event: competition::Event) -> Result<i64, String> {
    using(&state, |db| competition::save_event(db, event))
}

#[tauri::command]
pub fn event_entries(
    state: State<'_, Storage>,
    id: i64,
) -> Result<Vec<competition::EventEntry>, String> {
    using(&state, |db| competition::entries(db, id))
}

#[tauri::command]
pub fn add_event_entry(
    state: State<'_, Storage>,
    event_id: i64,
    team_id: Option<i64>,
    student_no: Option<String>,
) -> Result<(), String> {
    using(&state, |db| {
        competition::add_entry(db, event_id, team_id, student_no.as_deref())
    })
}

#[tauri::command]
pub fn update_event_entry(
    state: State<'_, Storage>,
    id: i64,
    status: competition::EntryStatus,
) -> Result<(), String> {
    using(&state, |db| competition::update_entry(db, id, status))
}

#[tauri::command]
pub async fn export_event(app: AppHandle, id: i64) -> Result<bool, String> {
    let path = path_choice(
        app.dialog()
            .file()
            .add_filter("赛事名单 CSV", &["csv"])
            .set_file_name("event.csv")
            .blocking_save_file(),
    )?;
    let Some(path) = path else {
        return Ok(false);
    };
    blocking(&app, |state| {
        protect_primary(state, &path)?;
        using(state, |db| {
            let event = competition::workspace(db)?
                .events
                .into_iter()
                .find(|event| event.id == Some(id))
                .ok_or("赛事不存在。")?;
            let mut rows = Vec::new();
            for entry in competition::entries(db, id)? {
                for member in entry.roster {
                    rows.push(vec![
                        event.name.clone(),
                        event.day.clone(),
                        entry.label.clone(),
                        member.student_no,
                        member.name,
                        member.cohort,
                        entry.status.application.clone(),
                        entry.status.competed.clone(),
                        entry.status.result.clone(),
                        entry.status.award.clone(),
                    ]);
                }
            }
            exchange::write_csv(
                &path,
                &[
                    "赛事",
                    "日期",
                    "报名名称",
                    "学号",
                    "姓名",
                    "分组",
                    "官方状态",
                    "参赛情况",
                    "成绩",
                    "奖项",
                ],
                rows,
            )?;
            Ok(true)
        })
    })
}

#[tauri::command]
pub fn save_plan(state: State<'_, Storage>, plan: planning::Plan) -> Result<(), String> {
    using(&state, |db| planning::save_plan(db, plan))
}

#[tauri::command]
pub async fn import_problem_set(app: AppHandle) -> Result<Option<String>, String> {
    let path = path_choice(
        app.dialog()
            .file()
            .add_filter("OJ Insight 题单", &["json"])
            .blocking_pick_file(),
    )?;
    let Some(path) = path else {
        return Ok(None);
    };
    blocking(&app, |state| {
        using(state, |db| {
            Ok(Some(planning::save_set(db, &exchange::read_text(&path)?)?))
        })
    })
}

#[tauri::command]
pub fn create_task(state: State<'_, Storage>, input: planning::TaskInput) -> Result<i64, String> {
    using(&state, |db| planning::create_task(db, input))
}

#[tauri::command]
pub fn task_members(
    state: State<'_, Storage>,
    id: i64,
) -> Result<Vec<planning::TaskMember>, String> {
    using(&state, |db| planning::task_members(db, id))
}

#[tauri::command]
pub fn review_task(
    state: State<'_, Storage>,
    id: i64,
    student_no: String,
    verdict: String,
    evidence: String,
) -> Result<(), String> {
    using(&state, |db| {
        planning::review_task(db, id, &student_no, &verdict, &evidence)
    })
}

#[tauri::command]
pub fn save_member(state: State<'_, Storage>, input: MemberInput) -> Result<(), String> {
    using(&state, |db| db::save_member(db, input))
}

#[tauri::command]
pub fn member_history(
    state: State<'_, Storage>,
    student_no: String,
) -> Result<Vec<Change>, String> {
    using(&state, |db| {
        db::query(
            db,
            "SELECT changed_at,detail FROM member_history WHERE student_no=?1 ORDER BY id DESC",
            [student_no],
            |r| {
                Ok(Change {
                    changed_at: r.get(0)?,
                    detail: r.get(1)?,
                })
            },
        )
    })
}

#[tauri::command]
pub fn create_round(state: State<'_, Storage>, name: String, day: String) -> Result<i64, String> {
    using(&state, |db| {
        db.execute(
            "INSERT INTO recruitment_rounds(name,day) VALUES(?1,?2)",
            params![db::required(&name, "批次名称")?, db::day(&day)?],
        )?;
        Ok(db.last_insert_rowid())
    })
}

#[tauri::command]
pub fn list_applications(
    state: State<'_, Storage>,
    round: i64,
) -> Result<Vec<Application>, String> {
    using(&state, |db| {
        db::query(
            db,
            "SELECT id,student_no,name,cohort,outcome FROM applications
        WHERE round_id=?1 ORDER BY CASE WHEN outcome='待审核' THEN 0 ELSE 1 END,student_no",
            [round],
            |r| {
                Ok(Application {
                    id: r.get(0)?,
                    student_no: r.get(1)?,
                    name: r.get(2)?,
                    cohort: r.get(3)?,
                    outcome: r.get(4)?,
                })
            },
        )
    })
}

#[tauri::command]
pub fn review_application(
    state: State<'_, Storage>,
    id: i64,
    outcome: String,
    reason: String,
) -> Result<(), String> {
    using(&state, |db| db::review(db, id, &outcome, &reason))
}

#[tauri::command]
pub async fn read_roster_file(app: AppHandle) -> Result<Option<String>, String> {
    let path = path_choice(
        app.dialog()
            .file()
            .add_filter("CSV 名单", &["csv"])
            .blocking_pick_file(),
    )?;
    path.map(|path| exchange::read_text(&path).map_err(|e| e.to_string()))
        .transpose()
}

#[tauri::command]
pub fn import_roster(
    state: State<'_, Storage>,
    text: String,
    round: Option<i64>,
    commit: bool,
) -> Result<RosterPreview, String> {
    using(&state, |db| db::import_roster(db, &text, round, commit))
}

#[tauri::command]
pub fn create_camp(state: State<'_, Storage>, input: CampInput) -> Result<i64, String> {
    using(&state, |db| db::create_camp(db, input))
}

#[tauri::command]
pub fn camp_members(state: State<'_, Storage>, id: i64) -> Result<Vec<CampMember>, String> {
    using(&state, |db| db::camp_roster(db, id))
}

#[tauri::command]
pub fn finish_camp(
    state: State<'_, Storage>,
    id: i64,
    summary: String,
    archived: bool,
) -> Result<(), String> {
    using(&state, |db| {
        if archived {
            db::required(&summary, "集训总结")?;
        }
        if db.execute(
            "UPDATE camps SET summary=?2,archived=?3 WHERE id=?1",
            params![id, summary.trim(), archived],
        )? == 0
        {
            return Err("集训不存在。".into());
        }
        Ok(())
    })
}

#[tauri::command]
pub fn save_session(
    state: State<'_, Storage>,
    id: Option<i64>,
    input: SessionInput,
) -> Result<i64, String> {
    using(&state, |db| db::save_session(db, id, input))
}

#[tauri::command]
pub fn session_members(state: State<'_, Storage>, id: i64) -> Result<Vec<SessionMember>, String> {
    using(&state, |db| db::session_roster(db, id))
}

#[tauri::command]
pub fn save_results(
    state: State<'_, Storage>,
    id: i64,
    records: Vec<SessionResult>,
) -> Result<(), String> {
    using(&state, |db| db::save_results(db, id, records))
}

#[tauri::command]
pub async fn import_scores(app: AppHandle, id: i64) -> Result<Option<usize>, String> {
    let path = path_choice(
        app.dialog()
            .file()
            .add_filter("成绩 CSV", &["csv"])
            .blocking_pick_file(),
    )?;
    let Some(path) = path else {
        return Ok(None);
    };
    blocking(&app, |state| {
        using(state, |db| {
            let updates = exchange::read_score_updates(
                &exchange::read_text(&path)?,
                db::session_roster(db, id)?,
            )?;
            let count = updates.len();
            db::save_results(db, id, updates)?;
            Ok(Some(count))
        })
    })
}

#[tauri::command]
pub async fn export_session(app: AppHandle, id: i64) -> Result<bool, String> {
    let path = path_choice(
        app.dialog()
            .file()
            .add_filter("CSV 报表", &["csv"])
            .set_file_name("training.csv")
            .blocking_save_file(),
    )?;
    let Some(path) = path else {
        return Ok(false);
    };
    blocking(&app, |state| {
        protect_primary(state, &path)?;
        using(state, |db| {
            let session = db::sessions(db)?
                .into_iter()
                .find(|s| s.id == id)
                .ok_or("该训练场次不存在。")?;
            let rows = db::session_roster(db, id)?.into_iter().map(|r| {
                let mut values = vec![
                    session.day.clone(),
                    session.title.clone(),
                    session.requirement.clone(),
                    r.student_no,
                    r.name,
                    r.cohort,
                    r.result,
                    r.score,
                    r.follow_up,
                ];
                if session.attendance_enabled {
                    values.insert(6, r.attendance);
                }
                values
            });
            let mut headers = vec![
                "日期",
                "场次",
                "训练要求",
                "学号",
                "姓名",
                "分组",
                "完成情况",
                "成绩",
                "跟进备注",
            ];
            if session.attendance_enabled {
                headers.insert(6, "出勤");
            }
            exchange::write_csv(&path, &headers, rows)?;
            Ok(true)
        })
    })
}

#[tauri::command]
pub async fn export_camp(app: AppHandle, id: i64) -> Result<bool, String> {
    let path = path_choice(
        app.dialog()
            .file()
            .add_filter("CSV 报表", &["csv"])
            .set_file_name("camp.csv")
            .blocking_save_file(),
    )?;
    let Some(path) = path else {
        return Ok(false);
    };
    blocking(&app, |state| {
        protect_primary(state, &path)?;
        using(state, |db| {
            let camp = db::camps(db)?
                .into_iter()
                .find(|camp| camp.id == id)
                .ok_or("集训不存在。")?;
            let use_attendance = camp.mode != "线上" && camp.attendance;
            let rows = db::camp_roster(db, id)?.into_iter().map(|r| {
                let mut values = vec![camp.name.clone(), r.student_no, r.name, r.cohort];
                if use_attendance {
                    values.extend([
                        r.present.to_string(),
                        r.absent.to_string(),
                        r.leave.to_string(),
                        r.unknown.to_string(),
                    ]);
                }
                values.push(camp.summary.clone());
                values
            });
            let mut headers = vec!["集训", "学号", "姓名", "分组"];
            if use_attendance {
                headers.extend(["到场", "缺席", "请假", "未登记"]);
            }
            headers.push("集训总结");
            exchange::write_csv(&path, &headers, rows)?;
            Ok(true)
        })
    })
}

#[tauri::command]
pub fn member_accounts(
    state: State<'_, Storage>,
    student_no: String,
) -> Result<Vec<Account>, String> {
    using(&state, |db| db::accounts(db, &student_no))
}

#[tauri::command]
pub fn bind_account(
    state: State<'_, Storage>,
    student_no: String,
    platform: String,
    handle: String,
) -> Result<(), String> {
    using(&state, |db| {
        db::bind_account(db, &student_no, &platform, &handle)
    })
}

#[tauri::command]
pub async fn import_snapshot(app: AppHandle, student_no: String) -> Result<Option<usize>, String> {
    let path = path_choice(
        app.dialog()
            .file()
            .add_filter("无凭据 OJ 快照", &["json"])
            .blocking_pick_file(),
    )?;
    let Some(path) = path else {
        return Ok(None);
    };
    blocking(&app, |state| {
        using(state, |db| {
            let snapshot: SnapshotInput = serde_json::from_str(&exchange::read_text(&path)?)?;
            Ok(Some(db::import_snapshot(db, &student_no, snapshot)?))
        })
    })
}

#[tauri::command]
pub async fn backup(app: AppHandle) -> Result<bool, String> {
    let path = path_choice(
        app.dialog()
            .file()
            .add_filter("Coach 备份", &["sqlite3"])
            .set_file_name("Coach.sqlite3")
            .blocking_save_file(),
    )?;
    let Some(path) = path else {
        return Ok(false);
    };
    blocking(&app, |state| {
        protect_primary(state, &path)?;
        using(state, |db| {
            db::copy_db(db, &mut Connection::open(path)?)?;
            Ok(true)
        })
    })
}

#[tauri::command]
pub async fn restore(app: AppHandle) -> Result<Option<String>, String> {
    let path = path_choice(
        app.dialog()
            .file()
            .add_filter("Coach 备份", &["sqlite3"])
            .blocking_pick_file(),
    )?;
    let Some(path) = path else {
        return Ok(None);
    };
    blocking(&app, |state| {
        protect_primary(state, &path)?;
        using(state, |db| {
            let suffix = Utc::now().format("%Y%m%d-%H%M%S-%f");
            let filename = format!("restore-before-{suffix}.sqlite3");
            db::restore(db, &path, &state.path.with_file_name(&filename))?;
            Ok(Some(filename))
        })
    })
}
