use crate::db::{day, query, required, AppResult};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize, Serialize)]
pub struct Plan {
    pub id: Option<i64>,
    pub parent_id: Option<i64>,
    pub student_no: Option<String>,
    pub name: String,
    pub starts_on: String,
    pub ends_on: String,
    pub status: String,
    pub goal: String,
    pub notes: String,
}

#[derive(Serialize)]
pub struct ProblemSet {
    pub id: i64,
    pub title: String,
    pub count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema: String,
    schema_version: usize,
    title: String,
    problems: Vec<ManifestItem>,
}

#[derive(Deserialize)]
struct ManifestItem {
    problem: ManifestProblem,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestProblem {
    platform: String,
    problem_key: String,
    #[serde(default)]
    problem_id: String,
    #[serde(default)]
    name: String,
}

#[derive(Serialize)]
pub struct Task {
    pub id: i64,
    pub plan_id: Option<i64>,
    pub name: String,
    pub deadline: String,
    pub published_on: Option<String>,
    pub instruction: String,
    pub problems: i64,
}

#[derive(Deserialize)]
pub struct TaskInput {
    pub plan_id: Option<i64>,
    pub set_id: Option<i64>,
    pub name: String,
    pub deadline: String,
    pub published_on: Option<String>,
    pub instruction: String,
    pub student_nos: Vec<String>,
}

#[derive(Serialize)]
pub struct TaskMember {
    pub student_no: String,
    pub name: String,
    pub cohort: String,
    pub verdict: String,
    pub evidence: String,
    pub observed: i64,
}

#[derive(Serialize)]
pub struct Planning {
    pub plans: Vec<Plan>,
    pub sets: Vec<ProblemSet>,
    pub tasks: Vec<Task>,
}

pub fn workspace(db: &Connection) -> AppResult<Planning> {
    let plans = query(
        db,
        "SELECT id,parent_id,student_no,name,starts_on,ends_on,status,goal,notes
        FROM plans ORDER BY starts_on DESC,id DESC",
        [],
        |r| {
            Ok(Plan {
                id: r.get(0)?,
                parent_id: r.get(1)?,
                student_no: r.get(2)?,
                name: r.get(3)?,
                starts_on: r.get(4)?,
                ends_on: r.get(5)?,
                status: r.get(6)?,
                goal: r.get(7)?,
                notes: r.get(8)?,
            })
        },
    )?;
    let data: Vec<(i64, String, String)> = query(
        db,
        "SELECT id,title,manifest FROM problem_sets ORDER BY id DESC",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut sets = Vec::new();
    for (id, title, text) in data {
        sets.push(ProblemSet {
            id,
            title,
            count: manifest(&text)?.problems.len(),
        });
    }
    let tasks = query(
        db,
        "SELECT t.id,t.plan_id,t.name,t.deadline,t.published_on,t.instruction,COUNT(p.problem_id)
        FROM training_tasks t LEFT JOIN task_problems p ON t.id=p.task_id GROUP BY t.id
        ORDER BY t.deadline DESC,t.id DESC",
        [],
        |r| {
            Ok(Task {
                id: r.get(0)?,
                plan_id: r.get(1)?,
                name: r.get(2)?,
                deadline: r.get(3)?,
                published_on: r.get(4)?,
                instruction: r.get(5)?,
                problems: r.get(6)?,
            })
        },
    )?;
    Ok(Planning { plans, sets, tasks })
}

pub fn save_plan(db: &Connection, plan: Plan) -> AppResult<()> {
    let starts = day(&plan.starts_on)?;
    let ends = day(&plan.ends_on)?;
    if starts > ends || !["草稿", "执行中", "完成", "归档"].contains(&plan.status.as_str())
    {
        return Err("请检查计划日期和状态。".into());
    }
    if let Some(parent) = plan.parent_id {
        let (start, end, grandparent): (String, String, Option<i64>) = db.query_row(
            "SELECT starts_on,ends_on,parent_id FROM plans WHERE id=?1",
            [parent],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        if Some(parent) == plan.id || grandparent.is_some() || starts < start || ends > end {
            return Err("阶段计划必须属于整体计划，且日期在其范围内。".into());
        }
    }
    let name = required(&plan.name, "计划名称")?;
    if let Some(id) = plan.id {
        let out_of_range: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM plans WHERE parent_id=?1
            AND (starts_on<?2 OR ends_on>?3 OR ?4 IS NOT NULL))",
            params![id, starts, ends, plan.parent_id],
            |r| r.get(0),
        )?;
        if out_of_range {
            return Err("调整后的计划范围无法覆盖现有阶段。".into());
        }
        if db.execute(
            "UPDATE plans SET parent_id=?2,student_no=?3,name=?4,starts_on=?5,ends_on=?6,
            status=?7,goal=?8,notes=?9 WHERE id=?1",
            params![
                id,
                plan.parent_id,
                plan.student_no,
                name,
                starts,
                ends,
                plan.status,
                plan.goal,
                plan.notes
            ],
        )? == 0
        {
            return Err("该计划不存在。".into());
        }
    } else {
        db.execute(
            "INSERT INTO plans(parent_id,student_no,name,starts_on,ends_on,status,goal,notes)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                plan.parent_id,
                plan.student_no,
                name,
                starts,
                ends,
                plan.status,
                plan.goal,
                plan.notes
            ],
        )?;
    }
    Ok(())
}

fn manifest(text: &str) -> AppResult<Manifest> {
    let data: Manifest = serde_json::from_str(text)?;
    if data.schema != "com.ojinsight.problem-set"
        || data.schema_version != 1
        || data.problems.is_empty()
    {
        return Err("请选择包含题目的 OJ Insight v1 题单 JSON。".into());
    }
    required(&data.title, "题单标题")?;
    for row in &data.problems {
        required(&row.problem.platform, "平台")?;
        required(&row.problem.problem_key, "题目标识")?;
    }
    Ok(data)
}

pub fn save_set(db: &Connection, text: &str) -> AppResult<String> {
    let data = manifest(text)?;
    db.execute(
        "INSERT INTO problem_sets(title,manifest) VALUES(?1,?2)",
        params![data.title, text],
    )?;
    Ok(data.title)
}

fn platform_key(raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "luogu" => "洛谷".into(),
        "nowcoder" => "牛客".into(),
        "cf" | "codeforces" => "Codeforces".into(),
        "atc" | "atcoder" => "AtCoder".into(),
        "qoj" => "QOJ".into(),
        "leetcode" => "LeetCode".into(),
        _ => raw.to_owned(),
    }
}

pub fn create_task(db: &mut Connection, input: TaskInput) -> AppResult<i64> {
    let deadline = day(&input.deadline)?;
    let publish = input.published_on.as_deref().map(day).transpose()?;
    if matches!(&publish,Some(value) if *value > deadline) || input.student_nos.is_empty() {
        return Err("请检查发布日期、截止日期与任务名单。".into());
    }
    if input.set_id.is_none() && input.instruction.trim().is_empty() {
        return Err("请填写训练内容或关联题单。".into());
    }
    let tx = db.transaction()?;
    tx.execute(
        "INSERT INTO training_tasks(plan_id,set_id,name,deadline,published_on,instruction)
        VALUES(?1,?2,?3,?4,?5,?6)",
        params![
            input.plan_id,
            input.set_id,
            required(&input.name, "任务名称")?,
            deadline,
            publish,
            input.instruction
        ],
    )?;
    let id = tx.last_insert_rowid();
    for number in input.student_nos {
        if tx.execute(
            "INSERT INTO task_members(task_id,student_no,name,cohort)
            SELECT ?1,student_no,name,cohort FROM members WHERE student_no=?2 AND active=1",
            params![id, number],
        )? == 0
        {
            return Err("任务目标包含未知或已停训成员。".into());
        }
    }
    if let Some(set) = input.set_id {
        let text: String = tx.query_row(
            "SELECT manifest FROM problem_sets WHERE id=?1",
            [set],
            |r| r.get(0),
        )?;
        let mut problems = BTreeMap::new();
        for row in manifest(&text)?.problems {
            let problem = row.problem;
            let key = if problem.problem_id.trim().is_empty() {
                problem.problem_key
            } else {
                problem.problem_id
            };
            problems.insert(
                (platform_key(&problem.platform), key.trim().to_owned()),
                problem.name,
            );
        }
        for ((platform, problem_id), title) in problems {
            tx.execute(
                "INSERT INTO task_problems(task_id,platform,problem_id,title) VALUES(?1,?2,?3,?4)",
                params![id, platform, problem_id, title],
            )?;
        }
    }
    tx.commit()?;
    Ok(id)
}

pub fn task_members(db: &Connection, id: i64) -> AppResult<Vec<TaskMember>> {
    query(
        db,
        "SELECT m.student_no,m.name,m.cohort,m.verdict,m.evidence,
        (SELECT COUNT(*) FROM task_problems p WHERE p.task_id=m.task_id AND EXISTS(
          SELECT 1 FROM platform_accounts a JOIN snapshots s ON s.account_id=a.id
          JOIN accepted_problems ac ON ac.snapshot_id=s.id
          WHERE a.student_no=m.student_no AND a.platform=p.platform AND ac.problem_id=p.problem_id))
        FROM task_members m WHERE m.task_id=?1 ORDER BY m.cohort,m.student_no",
        [id],
        |r| {
            Ok(TaskMember {
                student_no: r.get(0)?,
                name: r.get(1)?,
                cohort: r.get(2)?,
                verdict: r.get(3)?,
                evidence: r.get(4)?,
                observed: r.get(5)?,
            })
        },
    )
}

pub fn review_task(
    db: &Connection,
    id: i64,
    student_no: &str,
    verdict: &str,
    evidence: &str,
) -> AppResult<()> {
    if !["已完成", "未完成", "待核对"].contains(&verdict) {
        return Err("未知任务完成状态。".into());
    }
    if verdict != "待核对" {
        required(evidence, "完成情况依据")?;
    }
    if db.execute(
        "UPDATE task_members SET verdict=?3,evidence=?4 WHERE task_id=?1 AND student_no=?2",
        params![id, student_no, verdict, evidence],
    )? == 0
    {
        return Err("该成员不在任务名单中。".into());
    }
    Ok(())
}
