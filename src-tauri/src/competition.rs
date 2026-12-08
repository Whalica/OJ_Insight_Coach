use crate::db::{day, query, required, AppResult};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize)]
pub struct RosterMember {
    pub student_no: String,
    pub name: String,
    pub cohort: String,
}

#[derive(Serialize)]
pub struct TeamMember {
    pub student_no: String,
    pub name: String,
    pub starts_on: String,
    pub ends_on: Option<String>,
    pub active: bool,
}

#[derive(Deserialize, Serialize)]
pub struct Team {
    pub id: Option<i64>,
    pub name: String,
    pub state: String,
    pub notes: String,
}

#[derive(Deserialize, Serialize)]
pub struct Event {
    pub id: Option<i64>,
    pub name: String,
    pub category: String,
    pub day: String,
    pub url: String,
    pub location: String,
    pub notes: String,
}

#[derive(Deserialize, Serialize)]
pub struct EntryStatus {
    pub application: String,
    pub fee_due: i64,
    pub fee_paid: i64,
    pub currency: String,
    pub competed: String,
    pub result: String,
    pub award: String,
    pub review: String,
}

#[derive(Serialize)]
pub struct EventEntry {
    pub id: i64,
    pub label: String,
    pub status: EntryStatus,
    pub roster: Vec<RosterMember>,
}

#[derive(Serialize)]
pub struct Competition {
    pub teams: Vec<Team>,
    pub events: Vec<Event>,
}

pub fn workspace(db: &Connection) -> AppResult<Competition> {
    Ok(Competition {
        teams: query(
            db,
            "SELECT id,name,state,notes FROM teams ORDER BY id DESC",
            [],
            |r| {
                Ok(Team {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    state: r.get(2)?,
                    notes: r.get(3)?,
                })
            },
        )?,
        events: query(
            db,
            "SELECT id,name,category,day,url,location,notes FROM events ORDER BY day DESC,id DESC",
            [],
            |r| {
                Ok(Event {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    category: r.get(2)?,
                    day: r.get(3)?,
                    url: r.get(4)?,
                    location: r.get(5)?,
                    notes: r.get(6)?,
                })
            },
        )?,
    })
}

pub fn save_team(db: &Connection, team: Team) -> AppResult<i64> {
    let name = required(&team.name, "队名")?;
    if !["筹备", "有效", "归档"].contains(&team.state.as_str()) {
        return Err("请选择正确的队伍状态。".into());
    }
    if let Some(id) = team.id {
        if db.execute(
            "UPDATE teams SET name=?2,state=?3,notes=?4 WHERE id=?1",
            params![id, name, team.state, team.notes],
        )? == 0
        {
            return Err("该队伍不存在。".into());
        }
        Ok(id)
    } else {
        db.execute(
            "INSERT INTO teams(name,state,notes) VALUES(?1,?2,?3)",
            params![name, team.state, team.notes],
        )?;
        Ok(db.last_insert_rowid())
    }
}

pub fn team_members(db: &Connection, id: i64) -> AppResult<Vec<TeamMember>> {
    query(
        db,
        "SELECT m.student_no,m.name,e.starts_on,e.ends_on,m.active
        FROM team_members e JOIN members m USING(student_no) WHERE e.team_id=?1
        ORDER BY e.ends_on IS NOT NULL,e.starts_on DESC,e.id DESC",
        [id],
        |r| {
            Ok(TeamMember {
                student_no: r.get(0)?,
                name: r.get(1)?,
                starts_on: r.get(2)?,
                ends_on: r.get(3)?,
                active: r.get(4)?,
            })
        },
    )
}

pub fn change_roster(
    db: &mut Connection,
    id: i64,
    date: &str,
    numbers: Vec<String>,
) -> AppResult<()> {
    let when = day(date)?;
    let requested: HashSet<_> = numbers.into_iter().collect();
    let tx = db.transaction()?;
    let state: String = tx.query_row("SELECT state FROM teams WHERE id=?1", [id], |r| r.get(0))?;
    if state == "归档" {
        return Err("已归档队伍的阵容不可调整。".into());
    }
    let current = team_members(&tx, id)?;
    for row in current.iter().filter(|row| row.ends_on.is_none()) {
        if !requested.contains(&row.student_no) {
            if when < row.starts_on {
                return Err("阵容调整日期早于该成员的入队日期。".into());
            }
            tx.execute("UPDATE team_members SET ends_on=?3 WHERE team_id=?1 AND student_no=?2 AND ends_on IS NULL",
                       params![id,row.student_no,when])?;
        }
    }
    for number in requested.iter() {
        if current
            .iter()
            .any(|row| &row.student_no == number && row.ends_on.is_none())
        {
            continue;
        }
        if current.iter().any(|row| {
            &row.student_no == number && row.ends_on.as_ref().is_some_and(|end| end > &when)
        }) {
            return Err("阵容调整日期与现有历史区间重叠。".into());
        }
        if tx.execute(
            "INSERT INTO team_members(team_id,student_no,starts_on)
            SELECT ?1,student_no,?3 FROM members WHERE student_no=?2 AND active=1",
            params![id, number, when],
        )? == 0
        {
            return Err("只能加入有效在训成员。".into());
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn save_event(db: &Connection, event: Event) -> AppResult<i64> {
    let name = required(&event.name, "赛事名称")?;
    let date = day(&event.day)?;
    if !["通用赛事", "XCPC 网络赛", "XCPC 赛站"].contains(&event.category.as_str()) {
        return Err("请选择赛事类型。".into());
    }
    if let Some(id) = event.id {
        if db.execute(
            "UPDATE events SET name=?2,category=?3,day=?4,url=?5,location=?6,notes=?7 WHERE id=?1",
            params![
                id,
                name,
                event.category,
                date,
                event.url,
                event.location,
                event.notes
            ],
        )? == 0
        {
            return Err("该赛事不存在。".into());
        }
        Ok(id)
    } else {
        db.execute(
            "INSERT INTO events(name,category,day,url,location,notes) VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                name,
                event.category,
                date,
                event.url,
                event.location,
                event.notes
            ],
        )?;
        Ok(db.last_insert_rowid())
    }
}

pub fn add_entry(
    db: &mut Connection,
    event_id: i64,
    team_id: Option<i64>,
    student_no: Option<&str>,
) -> AppResult<()> {
    let tx = db.transaction()?;
    let event_day: String =
        tx.query_row("SELECT day FROM events WHERE id=?1", [event_id], |r| {
            r.get(0)
        })?;
    let (label, roster) = match (team_id, student_no) {
        (Some(team), None) => {
            let name = tx.query_row(
                "SELECT name FROM teams WHERE id=?1 AND state='有效'",
                [team],
                |r| r.get(0),
            )?;
            let members = query(
                &tx,
                "SELECT DISTINCT m.student_no,m.name,m.cohort FROM members m
                JOIN team_members tm USING(student_no) WHERE tm.team_id=?1 AND tm.starts_on<=?2
                AND (tm.ends_on IS NULL OR tm.ends_on>?2) AND m.active=1",
                params![team, event_day],
                roster_row,
            )?;
            (name, members)
        }
        (None, Some(student)) => {
            let member = tx.query_row(
                "SELECT student_no,name,cohort FROM members WHERE student_no=?1 AND active=1",
                [student],
                roster_row,
            )?;
            (member.name.clone(), vec![member])
        }
        _ => return Err("请选择一位选手或一支有效队伍。".into()),
    };
    if roster.is_empty() {
        return Err("报名名单为空，请检查队员日期与在训状态。".into());
    }
    let members = roster
        .iter()
        .map(|m| m.student_no.as_str())
        .collect::<HashSet<_>>();
    let existing = query(
        &tx,
        "SELECT m.student_no FROM entry_members m JOIN event_entries e ON m.entry_id=e.id
        WHERE e.event_id=?1 AND e.application!='取消'",
        [event_id],
        |r| r.get::<_, String>(0),
    )?;
    if existing
        .iter()
        .any(|number| members.contains(number.as_str()))
    {
        return Err("有成员已登记到该赛事的另一份有效报名。".into());
    }
    tx.execute(
        "INSERT INTO event_entries(event_id,team_id,label) VALUES(?1,?2,?3)",
        params![event_id, team_id, label],
    )?;
    let entry_id = tx.last_insert_rowid();
    for member in roster {
        tx.execute(
            "INSERT INTO entry_members(entry_id,student_no,name,cohort) VALUES(?1,?2,?3,?4)",
            params![entry_id, member.student_no, member.name, member.cohort],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn roster_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RosterMember> {
    Ok(RosterMember {
        student_no: row.get(0)?,
        name: row.get(1)?,
        cohort: row.get(2)?,
    })
}

pub fn entries(db: &Connection, event_id: i64) -> AppResult<Vec<EventEntry>> {
    let mut entries = query(
        db,
        "SELECT id,label,application,fee_due,fee_paid,currency,competed,result,award,review
        FROM event_entries WHERE event_id=?1 ORDER BY id",
        [event_id],
        |r| {
            Ok(EventEntry {
                id: r.get(0)?,
                label: r.get(1)?,
                roster: Vec::new(),
                status: EntryStatus {
                    application: r.get(2)?,
                    fee_due: r.get(3)?,
                    fee_paid: r.get(4)?,
                    currency: r.get(5)?,
                    competed: r.get(6)?,
                    result: r.get(7)?,
                    award: r.get(8)?,
                    review: r.get(9)?,
                },
            })
        },
    )?;
    for entry in &mut entries {
        entry.roster = query(db,"SELECT student_no,name,cohort FROM entry_members WHERE entry_id=?1 ORDER BY student_no",
                             [entry.id],roster_row)?;
    }
    Ok(entries)
}

pub fn update_entry(db: &Connection, id: i64, status: EntryStatus) -> AppResult<()> {
    if !["准备中", "已提交", "官方确认", "取消"].contains(&status.application.as_str())
        || !["未登记", "已参赛", "未参赛"].contains(&status.competed.as_str())
        || status.fee_due < 0
        || status.fee_paid < 0
        || status.currency.len() != 3
        || !status
            .currency
            .bytes()
            .all(|value| value.is_ascii_uppercase())
    {
        return Err("请检查报名、参赛、费用和币种。".into());
    }
    if status.application != "取消" && db.query_row("SELECT EXISTS(
        SELECT 1 FROM event_entries e JOIN entry_members m ON m.entry_id=e.id
        JOIN entry_members other ON other.student_no=m.student_no AND other.entry_id!=e.id
        JOIN event_entries competing ON competing.id=other.entry_id AND competing.event_id=e.event_id
        WHERE e.id=?1 AND competing.application!='取消')",[id],|r|r.get::<_,bool>(0))? {
        return Err("有成员已在该赛事的另一份有效报名中。".into());
    }
    if db.execute(
        "UPDATE event_entries SET application=?2,fee_due=?3,fee_paid=?4,currency=?5,competed=?6,
        result=?7,award=?8,review=?9 WHERE id=?1",
        params![
            id,
            status.application,
            status.fee_due,
            status.fee_paid,
            status.currency,
            status.competed,
            status.result,
            status.award,
            status.review
        ],
    )? == 0
    {
        return Err("该报名记录不存在。".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_keeps_the_roster_after_a_team_change() -> AppResult<()> {
        let directory = std::env::temp_dir();
        let path = directory.join(format!(
            "coach-team-test-{}-{}.sqlite3",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let result = (|| -> AppResult<()> {
            let mut db = crate::db::open(&path)?;
            crate::db::import_roster(&mut db, "学号,姓名\n001,甲\n002,乙", None, true)?;
            let team = save_team(
                &db,
                Team {
                    id: None,
                    name: "试验队".into(),
                    state: "有效".into(),
                    notes: "".into(),
                },
            )?;
            change_roster(&mut db, team, "2027-01-01", vec!["001".into()])?;
            let event = save_event(
                &db,
                Event {
                    id: None,
                    name: "邀请赛".into(),
                    category: "通用赛事".into(),
                    day: "2027-01-10".into(),
                    url: "".into(),
                    location: "".into(),
                    notes: "".into(),
                },
            )?;
            add_entry(&mut db, event, Some(team), None)?;
            assert!(add_entry(&mut db, event, None, Some("001")).is_err());
            change_roster(&mut db, team, "2027-01-05", vec!["002".into()])?;
            assert_eq!(entries(&db, event)?[0].roster[0].student_no, "001");
            assert!(team_members(&db, team)?
                .iter()
                .any(|m| m.student_no == "001" && m.ends_on.is_some()));
            Ok(())
        })();
        let cleanup = std::fs::remove_file(path);
        result?;
        cleanup?;
        Ok(())
    }
}
