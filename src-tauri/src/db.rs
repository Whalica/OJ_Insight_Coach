use crate::models::*;
use chrono::{NaiveDate, Utc};
use rusqlite::{
    backup::Backup, params, Connection, DatabaseName, OpenFlags, OptionalExtension, Params, Row,
    TransactionBehavior,
};
use std::{collections::HashSet, path::Path, time::Duration};

pub type AppResult<T> = Result<T, Box<dyn std::error::Error>>;
const APP_ID: i64 = 0x4F4A4943;
const VERSION: i64 = 4;

pub fn open(path: &Path) -> AppResult<Connection> {
    let mut db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
    )?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.pragma_update(None, "trusted_schema", false)?;
    db.busy_timeout(Duration::from_secs(5))?;
    if db.is_readonly(DatabaseName::Main)? {
        return Err("主档为只读，请使用有写入权限的数据目录。".into());
    }
    migrate(&mut db, true)?;
    let probe = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Change a header value and roll it back to verify both database and journal writes.
    probe.pragma_update(None, "user_version", VERSION + 1)?;
    probe.rollback()?;
    Ok(db)
}

fn migrate(db: &mut Connection, allow_create: bool) -> AppResult<()> {
    let app: i64 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
    let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let empty = app == 0
        && version == 0
        && allow_create
        && !db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
            r.get::<_, bool>(0)
        })?;
    if !empty && !(app == APP_ID && (1..=VERSION).contains(&version)) {
        return Err("该文件的 Coach 数据版本不受支持。".into());
    }
    if version < VERSION {
        let tx = db.transaction()?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.pragma_update(None, "application_id", APP_ID)?;
        tx.pragma_update(None, "user_version", VERSION)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn copy_db(source: &Connection, destination: &mut Connection) -> AppResult<()> {
    Backup::new(source, destination)?.run_to_completion(64, Duration::from_millis(15), None)?;
    Ok(())
}

fn staged_backup(source: &Path) -> AppResult<Connection> {
    let file = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    file.pragma_update(None, "trusted_schema", false)?;
    let mut staged = Connection::open_in_memory()?;
    staged.pragma_update(None, "trusted_schema", false)?;
    copy_db(&file, &mut staged)?;
    migrate(&mut staged, false)?;
    let integrity: String = staged.pragma_query_value(None, "quick_check", |row| row.get(0))?;
    if integrity != "ok" || staged.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err("备份未通过完整性检查。".into());
    }
    if !staged.query_row(
        "SELECT COUNT(*) = 22 FROM sqlite_schema WHERE type='table' AND name IN
        ('members','camps','camp_members','sessions','camp_sessions','session_members',
         'recruitment_rounds','applications','member_history','platform_accounts','snapshots','accepted_problems',
         'plans','problem_sets','training_tasks','task_members','task_problems',
         'teams','team_members','events','event_entries','entry_members')",
        [], |r| r.get::<_, bool>(0),
    )? {
        return Err("备份数据库缺少业务表。".into());
    }
    Ok(staged)
}

pub fn restore(db: &mut Connection, source: &Path, previous: &Path) -> AppResult<()> {
    let staged = staged_backup(source)?;
    copy_db(db, &mut Connection::open(previous)?)?;
    copy_db(&staged, db)
}

pub fn import_legacy_once(source: &Path, destination: &Path) -> AppResult<()> {
    if destination.try_exists()? {
        return Ok(());
    }
    let staged = staged_backup(source)?;
    let suffix = Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let pending = destination.with_file_name(format!(
        ".coach-migration-{}-{suffix}.sqlite3",
        std::process::id()
    ));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)?;
    let operation = (|| -> AppResult<()> {
        copy_db(&staged, &mut Connection::open(&pending)?)?;
        match publish_migration(&pending, destination) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(error.into()),
        }
    })();
    let _ = std::fs::remove_file(pending);
    operation
}

#[cfg(not(windows))]
fn publish_migration(pending: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::hard_link(pending, destination)
}

#[cfg(windows)]
fn publish_migration(pending: &Path, destination: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }
    let source = pending.canonicalize()?;
    let target =
        source.with_file_name(destination.file_name().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "主档文件名无效")
        })?);
    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    let (from, to) = (wide(&source), wide(&target));
    // Zero flags publishes the complete file without replacing an existing main database.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn query<T, P: Params>(
    db: &Connection,
    sql: &str,
    values: P,
    row: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> AppResult<Vec<T>> {
    let mut statement = db.prepare(sql)?;
    let mapped = statement.query_map(values, row)?;
    Ok(mapped.collect::<rusqlite::Result<_>>()?)
}

pub fn day(raw: &str) -> AppResult<String> {
    Ok(NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d")
        .map_err(|_| "请输入有效的日期。")?
        .format("%Y-%m-%d")
        .to_string())
}

pub fn required<'a>(raw: &'a str, label: &str) -> AppResult<&'a str> {
    let cleaned = raw.trim();
    if cleaned.is_empty() || cleaned.len() > 4096 {
        return Err(format!("请检查{label}是否为空或过长。").into());
    }
    Ok(cleaned)
}

pub fn members(db: &Connection) -> AppResult<Vec<Member>> {
    query(
        db,
        "SELECT student_no,name,cohort,active FROM members ORDER BY active DESC,cohort,student_no",
        [],
        |r| {
            Ok(Member {
                student_no: r.get(0)?,
                name: r.get(1)?,
                cohort: r.get(2)?,
                active: r.get(3)?,
            })
        },
    )
}

pub fn save_member(db: &mut Connection, input: MemberInput) -> AppResult<()> {
    let student_no = required(&input.student_no, "学号")?;
    let name = required(&input.name, "姓名")?;
    let tx = db.transaction()?;
    let old = tx
        .query_row(
            "SELECT active FROM members WHERE student_no=?1",
            [student_no],
            |r| r.get::<_, bool>(0),
        )
        .optional()?;
    let reason = input.reason.trim();
    if old != Some(input.active) && reason.is_empty() {
        return Err("请填写建档或状态变更依据。".into());
    }
    if old.is_some() {
        tx.execute(
            "UPDATE members SET name=?2,cohort=?3,active=?4 WHERE student_no=?1",
            params![student_no, name, input.cohort.trim(), input.active],
        )?;
    } else {
        tx.execute(
            "INSERT INTO members(student_no,name,cohort,active) VALUES(?1,?2,?3,?4)",
            params![student_no, name, input.cohort.trim(), input.active],
        )?;
    }
    if old != Some(input.active) {
        let status = if input.active {
            "在训"
        } else {
            "停训归档"
        };
        tx.execute(
            "INSERT INTO member_history(student_no,detail) VALUES(?1,?2)",
            params![student_no, format!("{status}：{reason}")],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn parse_roster(text: &str) -> AppResult<Vec<RosterRow>> {
    let mut reader = csv::Reader::from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let headers = reader.headers()?.clone();
    if headers.iter().collect::<HashSet<_>>().len() != headers.len() {
        return Err("CSV 包含重复表头。".into());
    }
    let student_no = headers
        .iter()
        .position(|x| x == "学号")
        .ok_or("CSV 缺少学号列。")?;
    let name = headers
        .iter()
        .position(|x| x == "姓名")
        .ok_or("CSV 缺少姓名列。")?;
    let cohort = headers.iter().position(|x| x == "分组");
    let mut seen = HashSet::new();
    let mut output = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let id = required(&row[student_no], "学号")?;
        if !seen.insert(id.to_owned()) {
            return Err(format!("第 {} 行的学号 {id} 重复。", index + 2).into());
        }
        output.push(RosterRow {
            student_no: id.into(),
            name: required(&row[name], "姓名")?.into(),
            cohort: cohort
                .map(|index| row[index].trim())
                .unwrap_or_default()
                .into(),
        });
    }
    if output.is_empty() {
        return Err("CSV 没有成员记录。".into());
    }
    Ok(output)
}

pub fn import_roster(
    db: &mut Connection,
    text: &str,
    round: Option<i64>,
    commit: bool,
) -> AppResult<RosterPreview> {
    let rows = parse_roster(text)?;
    let tx = db.transaction()?;
    let mut added = 0;
    for row in &rows {
        let exists = if let Some(round_id) = round {
            tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM applications WHERE round_id=?1 AND student_no=?2)",
                params![round_id, row.student_no],
                |r| r.get::<_, bool>(0),
            )?
        } else {
            tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM members WHERE student_no=?1)",
                [&row.student_no],
                |r| r.get::<_, bool>(0),
            )?
        };
        if exists {
            continue;
        }
        added += 1;
        if commit {
            if let Some(round_id) = round {
                tx.execute(
                    "INSERT INTO applications(round_id,student_no,name,cohort) VALUES(?1,?2,?3,?4)",
                    params![round_id, row.student_no, row.name, row.cohort],
                )?;
            } else {
                tx.execute(
                    "INSERT INTO members(student_no,name,cohort,active) VALUES(?1,?2,?3,1)",
                    params![row.student_no, row.name, row.cohort],
                )?;
                tx.execute(
                    "INSERT INTO member_history(student_no,detail) VALUES(?1,'导入既有在训名单')",
                    [&row.student_no],
                )?;
            }
        }
    }
    tx.commit()?;
    Ok(RosterPreview {
        added,
        skipped: rows.len() - added,
        sample: rows.into_iter().take(8).collect(),
    })
}

pub fn review(db: &mut Connection, id: i64, outcome: &str, reason: &str) -> AppResult<()> {
    if !["同意", "拒绝"].contains(&outcome) {
        return Err("请选择审核结果。".into());
    }
    let reason = required(reason, "审核依据")?;
    let tx = db.transaction()?;
    let (student_no, name, cohort, previous): (String, String, String, String) = tx.query_row(
        "SELECT student_no,name,cohort,outcome FROM applications WHERE id=?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    if previous == "同意" && outcome != previous {
        return Err("已同意的申请存在入会记录，先在成员管理中登记停训或退出。".into());
    }
    if previous == outcome {
        return Err("该申请已记录相同结论。".into());
    }
    if outcome == "同意" {
        tx.execute(
            "INSERT INTO members(student_no,name,cohort,active) VALUES(?1,?2,?3,1)
                    ON CONFLICT(student_no) DO UPDATE SET active=1",
            params![student_no, name, cohort],
        )?;
    }
    tx.execute(
        "UPDATE applications SET outcome=?2 WHERE id=?1",
        params![id, outcome],
    )?;
    tx.execute(
        "INSERT INTO member_history(student_no,detail) VALUES(?1,?2)",
        params![
            student_no,
            format!("申请 #{id}：{previous} → {outcome}，{reason}")
        ],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn camps(db: &Connection) -> AppResult<Vec<Camp>> {
    query(db, "SELECT id,name,starts_on,ends_on,mode,attendance,summary,archived FROM camps ORDER BY starts_on DESC,id DESC", [], |r| {
        Ok(Camp { id:r.get(0)?, name:r.get(1)?, starts_on:r.get(2)?, ends_on:r.get(3)?,
                  mode:r.get(4)?, attendance:r.get(5)?, summary:r.get(6)?, archived:r.get(7)? })
    })
}

pub fn create_camp(db: &mut Connection, input: CampInput) -> AppResult<i64> {
    let start = day(&input.starts_on)?;
    let end = day(&input.ends_on)?;
    if end < start
        || !["线上", "线下", "混合"].contains(&input.mode.as_str())
        || input.student_nos.is_empty()
    {
        return Err("请检查日期、集训方式与参训名单。".into());
    }
    let tx = db.transaction()?;
    tx.execute(
        "INSERT INTO camps(name,starts_on,ends_on,mode,attendance) VALUES(?1,?2,?3,?4,?5)",
        params![
            required(&input.name, "集训名称")?,
            start,
            end,
            input.mode,
            input.mode != "线上" && input.attendance
        ],
    )?;
    let id = tx.last_insert_rowid();
    for student_no in input.student_nos {
        let added = tx.execute(
            "INSERT INTO camp_members(camp_id,student_no,name,cohort)
            SELECT ?1,student_no,name,cohort FROM members WHERE student_no=?2 AND active=1",
            params![id, student_no],
        )?;
        if added != 1 {
            return Err("集训名单包含不存在或已停训的成员。".into());
        }
    }
    tx.commit()?;
    Ok(id)
}

pub fn camp_roster(db: &Connection, id: i64) -> AppResult<Vec<CampMember>> {
    query(db, "SELECT cm.student_no,cm.name,cm.cohort,
        COUNT(CASE WHEN sm.attendance='到场' THEN 1 END),
        COUNT(CASE WHEN sm.attendance='缺席' THEN 1 END),
        COUNT(CASE WHEN sm.attendance='请假' THEN 1 END),
        COUNT(CASE WHEN sm.attendance='未登记' THEN 1 END)
        FROM camp_members cm JOIN camps c ON c.id=cm.camp_id
        LEFT JOIN camp_sessions cs ON c.id=cs.camp_id AND c.attendance=1 AND c.mode!='线上'
        LEFT JOIN session_members sm ON sm.session_id=cs.session_id AND sm.student_no=cm.student_no
        WHERE cm.camp_id=?1 GROUP BY cm.student_no,cm.name,cm.cohort ORDER BY cm.cohort,cm.student_no", [id], |r| {
        Ok(CampMember { student_no:r.get(0)?,name:r.get(1)?,cohort:r.get(2)?,
            present:r.get(3)?,absent:r.get(4)?,leave:r.get(5)?,unknown:r.get(6)? })
    })
}

pub fn sessions(db: &Connection) -> AppResult<Vec<Session>> {
    query(
        db,
        "SELECT s.id,s.day,s.title,s.cohort,s.requirement,cs.camp_id,
                CASE WHEN c.mode='线上' THEN 0 ELSE COALESCE(c.attendance,1) END
        FROM sessions s LEFT JOIN camp_sessions cs ON cs.session_id=s.id
        LEFT JOIN camps c ON c.id=cs.camp_id ORDER BY s.day DESC,s.id DESC",
        [],
        |r| {
            Ok(Session {
                id: r.get(0)?,
                day: r.get(1)?,
                title: r.get(2)?,
                cohort: r.get(3)?,
                requirement: r.get(4)?,
                camp_id: r.get(5)?,
                attendance_enabled: r.get(6)?,
            })
        },
    )
}

pub fn save_session(db: &mut Connection, id: Option<i64>, input: SessionInput) -> AppResult<i64> {
    let session_day = day(&input.day)?;
    let title = required(&input.title, "训练名称")?;
    let tx = db.transaction()?;
    let camp = if let Some(id) = id {
        tx.query_row(
            "SELECT camp_id FROM camp_sessions WHERE session_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()?
    } else {
        input.camp_id
    };
    if let Some(camp_id) = camp {
        let (start, end, archived): (String, String, bool) = tx.query_row(
            "SELECT starts_on,ends_on,archived FROM camps WHERE id=?1",
            [camp_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        if session_day < start || session_day > end || (archived && id.is_none()) {
            return Err("训练日期必须在集训范围内，且已归档的集训不能新建场次。".into());
        }
    }
    if let Some(id) = id {
        if tx.execute(
            "UPDATE sessions SET day=?2,title=?3,requirement=?4 WHERE id=?1",
            params![id, session_day, title, input.requirement.trim()],
        )? == 0
        {
            return Err("该训练场次不存在。".into());
        }
        tx.commit()?;
        return Ok(id);
    }
    tx.execute(
        "INSERT INTO sessions(day,title,cohort,requirement) VALUES(?1,?2,?3,?4)",
        params![
            session_day,
            title,
            input.cohort.trim(),
            input.requirement.trim()
        ],
    )?;
    let id = tx.last_insert_rowid();
    let roster_count = if let Some(camp_id) = camp {
        tx.execute(
            "INSERT INTO camp_sessions(session_id,camp_id) VALUES(?1,?2)",
            params![id, camp_id],
        )?;
        tx.execute("INSERT INTO session_members(session_id,student_no,name,cohort)
            SELECT ?1,cm.student_no,cm.name,cm.cohort FROM camp_members cm JOIN members m USING(student_no)
            WHERE cm.camp_id=?2 AND m.active=1 AND (?3='' OR cm.cohort=?3)",
            params![id,camp_id,input.cohort.trim()])?
    } else {
        tx.execute(
            "INSERT INTO session_members(session_id,student_no,name,cohort)
            SELECT ?1,student_no,name,cohort FROM members WHERE active=1 AND (?2='' OR cohort=?2)",
            params![id, input.cohort.trim()],
        )?
    };
    if roster_count == 0 {
        return Err("所选范围没有在训成员。".into());
    }
    tx.commit()?;
    Ok(id)
}

pub fn session_roster(db: &Connection, id: i64) -> AppResult<Vec<SessionMember>> {
    query(
        db,
        "SELECT student_no,name,cohort,attendance,result,score,follow_up
        FROM session_members WHERE session_id=?1 ORDER BY cohort,student_no",
        [id],
        |r| {
            Ok(SessionMember {
                student_no: r.get(0)?,
                name: r.get(1)?,
                cohort: r.get(2)?,
                attendance: r.get(3)?,
                result: r.get(4)?,
                score: r.get(5)?,
                follow_up: r.get(6)?,
            })
        },
    )
}

pub fn save_results(db: &mut Connection, id: i64, records: Vec<SessionResult>) -> AppResult<()> {
    let tx = db.transaction()?;
    let enabled = tx.query_row(
        "SELECT CASE WHEN c.mode='线上' THEN 0 ELSE COALESCE(c.attendance,1) END FROM sessions s
        LEFT JOIN camp_sessions cs ON cs.session_id=s.id LEFT JOIN camps c ON c.id=cs.camp_id
        WHERE s.id=?1",
        [id],
        |r| r.get::<_, bool>(0),
    )?;
    for row in records {
        if !ATTENDANCE.contains(&row.attendance.as_str()) || !RESULTS.contains(&row.result.as_str())
        {
            return Err("名册存在未知出勤或训练结果。".into());
        }
        let updated = tx.execute(
            "UPDATE session_members SET attendance=CASE WHEN ?7 THEN ?3 ELSE attendance END,
            result=?4,score=?5,follow_up=?6
            WHERE session_id=?1 AND student_no=?2",
            params![
                id,
                row.student_no,
                row.attendance,
                row.result,
                row.score.trim(),
                row.follow_up.trim(),
                enabled
            ],
        )?;
        if updated == 0 {
            return Err(format!("学号 {} 不在该场次名单。", row.student_no).into());
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn accounts(db: &Connection, student_no: &str) -> AppResult<Vec<Account>> {
    let stored: Vec<(i64, String, String, bool)> = query(db,
        "SELECT id,platform,handle,active FROM platform_accounts WHERE student_no=?1 ORDER BY active DESC,platform,id",
        [student_no], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    stored.into_iter().map(|(id,platform,handle,active)| {
        let snapshots = query(db, "SELECT s.collected_at,s.starts_on,s.ends_on,s.coverage,s.note,COUNT(p.problem_id)
            FROM snapshots s LEFT JOIN accepted_problems p ON s.id=p.snapshot_id WHERE s.account_id=?1
            GROUP BY s.id ORDER BY s.collected_at DESC", [id], |r| {
            Ok(Snapshot { collected_at:r.get(0)?,starts_on:r.get(1)?,ends_on:r.get(2)?,
                          coverage:r.get(3)?,note:r.get(4)?,problem_count:r.get(5)? })
        })?;
        Ok(Account { platform, handle, active, snapshots })
    }).collect()
}

pub fn bind_account(
    db: &mut Connection,
    student_no: &str,
    platform: &str,
    handle: &str,
) -> AppResult<()> {
    if !PLATFORMS.contains(&platform) {
        return Err("未知 OJ 平台。".into());
    }
    let handle = required(handle, "账号")?;
    let tx = db.transaction()?;
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM members WHERE student_no=?1 AND active=1)",
        [student_no],
        |r| r.get::<_, bool>(0),
    )? {
        return Err("只有在训成员可以绑定账号。".into());
    }
    let previous: Option<String> = tx
        .query_row(
            "SELECT handle FROM platform_accounts WHERE student_no=?1 AND platform=?2 AND active=1",
            params![student_no, platform],
            |r| r.get(0),
        )
        .optional()?;
    if previous.as_deref() != Some(handle) {
        tx.execute(
            "UPDATE platform_accounts SET active=0 WHERE student_no=?1 AND platform=?2",
            params![student_no, platform],
        )?;
        tx.execute(
            "INSERT INTO platform_accounts(student_no,platform,handle) VALUES(?1,?2,?3)
            ON CONFLICT(student_no,platform,handle) DO UPDATE SET active=1",
            params![student_no, platform, handle],
        )?;
        tx.execute(
            "INSERT INTO member_history(student_no,detail) VALUES(?1,?2)",
            params![student_no, format!("绑定 {platform} 账号 {handle}")],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn import_snapshot(
    db: &mut Connection,
    student_no: &str,
    snapshot: SnapshotInput,
) -> AppResult<usize> {
    if snapshot.schema_version != 1
        || !PLATFORMS.contains(&snapshot.platform.as_str())
        || !["逐题", "部分", "汇总", "未知"].contains(&snapshot.coverage.as_str())
    {
        return Err("训练快照格式、平台或覆盖标记不受支持。".into());
    }
    let collected = chrono::DateTime::parse_from_rfc3339(&snapshot.collected_at)?
        .with_timezone(&Utc)
        .to_rfc3339();
    let start = snapshot.starts_on.as_deref().map(day).transpose()?;
    let end = snapshot.ends_on.as_deref().map(day).transpose()?;
    if matches!((&start,&end),(Some(a),Some(b)) if a>b) {
        return Err("快照覆盖日期逆序。".into());
    }
    let tx = db.transaction()?;
    let account: i64 = tx
        .query_row(
            "SELECT a.id FROM platform_accounts a JOIN members m USING(student_no)
        WHERE a.student_no=?1 AND a.platform=?2 AND a.handle=?3 AND a.active=1 AND m.active=1",
            params![student_no, snapshot.platform, snapshot.handle],
            |r| r.get(0),
        )
        .optional()?
        .ok_or("快照账号与该成员当前绑定的账号不匹配。")?;
    let inserted = tx.execute(
        "INSERT INTO snapshots(account_id,collected_at,starts_on,ends_on,coverage,note)
        VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(account_id,collected_at) DO NOTHING",
        params![
            account,
            collected,
            start,
            end,
            snapshot.coverage,
            snapshot.note
        ],
    )?;
    if inserted == 0 {
        return Ok(0);
    }
    let id = tx.last_insert_rowid();
    let mut count = 0;
    for problem in snapshot.problems {
        let problem_day = problem.day.as_deref().map(day).transpose()?;
        count += tx.execute(
            "INSERT INTO accepted_problems(snapshot_id,problem_id,title,day)
            VALUES(?1,?2,?3,?4) ON CONFLICT(snapshot_id,problem_id) DO NOTHING",
            params![
                id,
                required(&problem.problem_id, "题目标识")?,
                problem.title,
                problem_day
            ],
        )?;
    }
    tx.commit()?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn online_camp_does_not_enable_attendance() -> AppResult<()> {
        let mut db = Connection::open_in_memory()?;
        migrate(&mut db, true)?;
        import_roster(&mut db, "学号,姓名\n001,甲", None, true)?;
        let camp = create_camp(
            &mut db,
            CampInput {
                name: "线上寒假营".into(),
                starts_on: "2027-01-01".into(),
                ends_on: "2027-01-07".into(),
                mode: "线上".into(),
                attendance: true,
                student_nos: vec!["001".into()],
            },
        )?;
        let session = save_session(
            &mut db,
            None,
            SessionInput {
                day: "2027-01-03".into(),
                title: "训练赛".into(),
                cohort: String::new(),
                requirement: String::new(),
                camp_id: Some(camp),
            },
        )?;
        assert!(!camps(&db)?[0].attendance);
        // Keep the old setting and record readable when opening data from previous builds.
        db.execute("UPDATE camps SET attendance=1 WHERE id=?1", [camp])?;
        db.execute(
            "UPDATE session_members SET attendance='请假' WHERE session_id=?1",
            [session],
        )?;
        assert!(!sessions(&db)?[0].attendance_enabled);
        save_results(
            &mut db,
            session,
            vec![SessionResult {
                student_no: "001".into(),
                attendance: "到场".into(),
                result: "已完成".into(),
                score: "3".into(),
                follow_up: String::new(),
            }],
        )?;
        assert_eq!(session_roster(&db, session)?[0].attendance, "请假");
        assert_eq!(camp_roster(&db, camp)?[0].leave, 0);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn startup_rejects_a_readonly_master() -> AppResult<()> {
        let suffix = format!("{}-{}", std::process::id(), Utc::now().timestamp_micros());
        let path = std::env::temp_dir().join(format!("coach-readonly-{suffix}.sqlite3"));
        drop(open(&path)?);
        let original = std::fs::metadata(&path)?.permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        std::fs::set_permissions(&path, readonly)?;
        let rejected = open(&path).is_err();
        std::fs::set_permissions(&path, original)?;
        std::fs::remove_file(path)?;
        assert!(
            rejected,
            "startup must not silently use a read-only database"
        );
        Ok(())
    }

    #[test]
    fn legacy_migration_keeps_both_databases_and_never_replaces_current_data() -> AppResult<()> {
        let suffix = format!("{}-{}", std::process::id(), Utc::now().timestamp_micros());
        let directory = std::env::temp_dir();
        let source = directory.join(format!("coach-source-{suffix}.sqlite3"));
        let target = directory.join(format!("coach-target-{suffix}.sqlite3"));
        let result = (|| -> AppResult<()> {
            let mut legacy = open(&source)?;
            import_roster(&mut legacy, "学号,姓名\n001,甲", None, true)?;
            import_legacy_once(&source, &target)?;
            let mut current = open(&target)?;
            assert_eq!(members(&current)?.len(), 1);
            import_roster(&mut current, "学号,姓名\n002,乙", None, true)?;
            import_legacy_once(&source, &target)?;
            assert_eq!(members(&current)?.len(), 2);
            assert_eq!(members(&legacy)?.len(), 1);
            Ok(())
        })();
        let _ = std::fs::remove_file(source);
        let _ = std::fs::remove_file(target);
        result
    }

    #[test]
    fn camp_keeps_the_roster_and_import_is_atomic() -> AppResult<()> {
        let mut db = Connection::open_in_memory()?;
        db.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut db, true)?;
        let roster = "学号,姓名,分组\n001,甲,A\n002,乙,B";
        assert_eq!(import_roster(&mut db, roster, None, false)?.added, 2);
        assert!(members(&db)?.is_empty());
        import_roster(&mut db, roster, None, true)?;
        let camp = create_camp(
            &mut db,
            CampInput {
                name: "Winter Camp".into(),
                starts_on: "2027-01-01".into(),
                ends_on: "2027-01-07".into(),
                mode: "线下".into(),
                attendance: true,
                student_nos: vec!["001".into()],
            },
        )?;
        let session = save_session(
            &mut db,
            None,
            SessionInput {
                day: "2027-01-03".into(),
                title: "专题训练".into(),
                cohort: String::new(),
                requirement: "提交训练结果".into(),
                camp_id: Some(camp),
            },
        )?;
        save_member(
            &mut db,
            MemberInput {
                student_no: "001".into(),
                name: "更正姓名".into(),
                cohort: "B".into(),
                active: false,
                reason: "已退出".into(),
            },
        )?;
        let result = |student_no: &str| SessionResult {
            student_no: student_no.into(),
            attendance: "到场".into(),
            result: "已完成".into(),
            score: "3".into(),
            follow_up: String::new(),
        };
        assert!(save_results(&mut db, session, vec![result("001"), result("002")]).is_err());
        let snapshot = session_roster(&db, session)?;
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].name, "甲");
        assert_eq!(snapshot[0].result, "待核对");
        save_results(&mut db, session, vec![result("001")])?;
        assert_eq!(camp_roster(&db, camp)?[0].present, 1);
        Ok(())
    }

    #[test]
    fn snapshot_requires_current_account_and_deduplicates() -> AppResult<()> {
        let mut db = Connection::open_in_memory()?;
        migrate(&mut db, true)?;
        import_roster(&mut db, "学号,姓名\n001,甲", None, true)?;
        bind_account(&mut db, "001", "QOJ", "old")?;
        bind_account(&mut db, "001", "QOJ", "current")?;
        let snapshot = |handle: &str| SnapshotInput {
            schema_version: 1,
            platform: "QOJ".into(),
            handle: handle.into(),
            collected_at: "2027-01-02T12:05:30+08:00".into(),
            starts_on: None,
            ends_on: None,
            coverage: "部分".into(),
            note: String::new(),
            problems: vec![ProblemInput {
                problem_id: "123".into(),
                title: "Test".into(),
                day: None,
            }],
        };
        assert!(import_snapshot(&mut db, "001", snapshot("old")).is_err());
        assert_eq!(import_snapshot(&mut db, "001", snapshot("current"))?, 1);
        assert_eq!(import_snapshot(&mut db, "001", snapshot("current"))?, 0);
        let accounts = accounts(&db, "001")?;
        assert_eq!(accounts[0].snapshots[0].problem_count, 1);
        assert!(!accounts[1].active);
        Ok(())
    }
}
