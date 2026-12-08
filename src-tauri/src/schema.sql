CREATE TABLE IF NOT EXISTS members (
    student_no TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    cohort TEXT NOT NULL DEFAULT '',
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);
CREATE TABLE IF NOT EXISTS camps (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    starts_on TEXT NOT NULL,
    ends_on TEXT NOT NULL CHECK (ends_on >= starts_on),
    mode TEXT NOT NULL CHECK (mode IN ('线上', '线下', '混合')),
    attendance INTEGER NOT NULL CHECK (attendance IN (0, 1)),
    summary TEXT NOT NULL DEFAULT '',
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1))
);
CREATE TABLE IF NOT EXISTS camp_members (
    camp_id INTEGER NOT NULL REFERENCES camps(id),
    student_no TEXT NOT NULL REFERENCES members(student_no),
    name TEXT NOT NULL,
    cohort TEXT NOT NULL,
    PRIMARY KEY (camp_id, student_no)
);
CREATE TABLE IF NOT EXISTS sessions (
    id INTEGER PRIMARY KEY,
    day TEXT NOT NULL,
    title TEXT NOT NULL,
    cohort TEXT NOT NULL,
    requirement TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS camp_sessions (
    session_id INTEGER PRIMARY KEY REFERENCES sessions(id),
    camp_id INTEGER NOT NULL REFERENCES camps(id)
);
CREATE TABLE IF NOT EXISTS session_members (
    session_id INTEGER NOT NULL REFERENCES sessions(id),
    student_no TEXT NOT NULL REFERENCES members(student_no),
    name TEXT NOT NULL,
    cohort TEXT NOT NULL,
    attendance TEXT NOT NULL DEFAULT '未登记'
        CHECK (attendance IN ('未登记', '到场', '缺席', '请假')),
    result TEXT NOT NULL DEFAULT '待核对'
        CHECK (result IN ('待核对', '已完成', '未完成')),
    score TEXT NOT NULL DEFAULT '',
    follow_up TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (session_id, student_no)
);
CREATE TABLE IF NOT EXISTS recruitment_rounds (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    day TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS applications (
    id INTEGER PRIMARY KEY,
    round_id INTEGER NOT NULL REFERENCES recruitment_rounds(id),
    student_no TEXT NOT NULL,
    name TEXT NOT NULL,
    cohort TEXT NOT NULL,
    outcome TEXT NOT NULL DEFAULT '待审核' CHECK (outcome IN ('待审核', '同意', '拒绝')),
    UNIQUE (round_id, student_no)
);
CREATE TABLE IF NOT EXISTS member_history (
    id INTEGER PRIMARY KEY,
    student_no TEXT NOT NULL,
    changed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    detail TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS platform_accounts (
    id INTEGER PRIMARY KEY,
    student_no TEXT NOT NULL REFERENCES members(student_no),
    platform TEXT NOT NULL,
    handle TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    UNIQUE (student_no, platform, handle)
);
CREATE UNIQUE INDEX IF NOT EXISTS current_account
    ON platform_accounts(student_no, platform) WHERE active = 1;
CREATE TABLE IF NOT EXISTS snapshots (
    id INTEGER PRIMARY KEY,
    account_id INTEGER NOT NULL REFERENCES platform_accounts(id),
    collected_at TEXT NOT NULL,
    starts_on TEXT,
    ends_on TEXT,
    coverage TEXT NOT NULL CHECK (coverage IN ('逐题', '部分', '汇总', '未知')),
    note TEXT NOT NULL,
    UNIQUE (account_id, collected_at)
);
CREATE TABLE IF NOT EXISTS accepted_problems (
    snapshot_id INTEGER NOT NULL REFERENCES snapshots(id),
    problem_id TEXT NOT NULL,
    title TEXT NOT NULL,
    day TEXT,
    PRIMARY KEY (snapshot_id, problem_id)
);
CREATE TABLE IF NOT EXISTS plans (
    id INTEGER PRIMARY KEY,
    parent_id INTEGER REFERENCES plans(id),
    student_no TEXT REFERENCES members(student_no),
    name TEXT NOT NULL,
    starts_on TEXT NOT NULL,
    ends_on TEXT NOT NULL CHECK (ends_on >= starts_on),
    status TEXT NOT NULL CHECK (status IN ('草稿', '执行中', '完成', '归档')),
    goal TEXT NOT NULL,
    notes TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS problem_sets (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    manifest TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS training_tasks (
    id INTEGER PRIMARY KEY,
    plan_id INTEGER REFERENCES plans(id),
    set_id INTEGER REFERENCES problem_sets(id),
    name TEXT NOT NULL,
    deadline TEXT NOT NULL,
    published_on TEXT,
    instruction TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS task_members (
    task_id INTEGER NOT NULL REFERENCES training_tasks(id),
    student_no TEXT NOT NULL REFERENCES members(student_no),
    name TEXT NOT NULL,
    cohort TEXT NOT NULL,
    verdict TEXT NOT NULL DEFAULT '待核对' CHECK (verdict IN ('待核对', '已完成', '未完成')),
    evidence TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (task_id, student_no)
);
CREATE TABLE IF NOT EXISTS task_problems (
    task_id INTEGER NOT NULL REFERENCES training_tasks(id),
    platform TEXT NOT NULL,
    problem_id TEXT NOT NULL,
    title TEXT NOT NULL,
    PRIMARY KEY (task_id, platform, problem_id)
);
CREATE TABLE IF NOT EXISTS teams (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('筹备', '有效', '归档')),
    notes TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS team_members (
    id INTEGER PRIMARY KEY,
    team_id INTEGER NOT NULL REFERENCES teams(id),
    student_no TEXT NOT NULL REFERENCES members(student_no),
    starts_on TEXT NOT NULL,
    ends_on TEXT,
    CHECK(ends_on IS NULL OR ends_on >= starts_on)
);
CREATE UNIQUE INDEX IF NOT EXISTS unique_current_team_member
    ON team_members(team_id,student_no) WHERE ends_on IS NULL;
CREATE TABLE IF NOT EXISTS events (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL CHECK(category IN ('通用赛事','XCPC 网络赛','XCPC 赛站')),
    day TEXT NOT NULL,
    url TEXT NOT NULL,
    location TEXT NOT NULL,
    notes TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS event_entries (
    id INTEGER PRIMARY KEY,
    event_id INTEGER NOT NULL REFERENCES events(id),
    team_id INTEGER REFERENCES teams(id),
    label TEXT NOT NULL,
    application TEXT NOT NULL DEFAULT '准备中' CHECK(application IN ('准备中','已提交','官方确认','取消')),
    fee_due INTEGER NOT NULL DEFAULT 0 CHECK(fee_due >= 0),
    fee_paid INTEGER NOT NULL DEFAULT 0 CHECK(fee_paid >= 0),
    currency TEXT NOT NULL DEFAULT 'CNY',
    competed TEXT NOT NULL DEFAULT '未登记' CHECK(competed IN ('未登记','已参赛','未参赛')),
    result TEXT NOT NULL DEFAULT '',
    award TEXT NOT NULL DEFAULT '',
    review TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS entry_members (
    entry_id INTEGER NOT NULL REFERENCES event_entries(id),
    student_no TEXT NOT NULL REFERENCES members(student_no),
    name TEXT NOT NULL,
    cohort TEXT NOT NULL,
    PRIMARY KEY(entry_id,student_no)
);
