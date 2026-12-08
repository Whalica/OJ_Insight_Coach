export const platforms = ["Codeforces", "AtCoder", "洛谷", "牛客", "QOJ", "LeetCode"];
export const attendance = ["未登记", "到场", "缺席", "请假"];
export const results = ["待核对", "已完成", "未完成"];

export interface Member {
  student_no: string;
  name: string;
  cohort: string;
  active: boolean;
}
export interface Camp {
  id: number;
  name: string;
  starts_on: string;
  ends_on: string;
  mode: string;
  attendance: boolean;
  summary: string;
  archived: boolean;
}
export interface CampMember {
  student_no: string;
  name: string;
  cohort: string;
  present: number;
  absent: number;
  leave: number;
  unknown: number;
}
export interface Session {
  id: number;
  day: string;
  title: string;
  cohort: string;
  requirement: string;
  camp_id: number | null;
  attendance_enabled: boolean;
}
export interface SessionMember {
  student_no: string;
  name: string;
  cohort: string;
  attendance: string;
  result: string;
  score: string;
  follow_up: string;
}
export interface RecruitmentRound {
  id: number;
  name: string;
  day: string;
}
export interface Application {
  id: number;
  student_no: string;
  name: string;
  cohort: string;
  outcome: string;
}
export interface Change { changed_at: string; detail: string }
export interface Snapshot {
  collected_at: string;
  starts_on: string | null;
  ends_on: string | null;
  coverage: string;
  note: string;
  problem_count: number;
}
export interface Account { platform: string; handle: string; active: boolean; snapshots: Snapshot[] }
export interface RosterPreview {
  added: number;
  skipped: number;
  sample: { student_no: string; name: string; cohort: string }[];
}
export interface Workspace {
  today: string;
  database_path: string;
  members: Member[];
  sessions: Session[];
  camps: Camp[];
  rounds: RecruitmentRound[];
  planning: { plans: Plan[]; sets: ProblemSet[]; tasks: Task[] };
  competition: { teams: Team[]; events: EventRecord[] };
}
export interface Team { id: number; name: string; state: string; notes: string }
export interface TeamMember {
  student_no: string; name: string; starts_on: string; ends_on: string | null; active: boolean;
}
export interface EventRecord {
  id: number; name: string; category: string; day: string; url: string; location: string; notes: string;
}
export interface EventStatus {
  application: string; fee_due: number; fee_paid: number; currency: string; competed: string;
  result: string; award: string; review: string;
}
export interface EventEntry { id: number; label: string; status: EventStatus; roster: Pick<Member, "student_no" | "name" | "cohort">[] }
export interface Plan {
  id: number;
  parent_id: number | null;
  student_no: string | null;
  name: string;
  starts_on: string;
  ends_on: string;
  status: string;
  goal: string;
  notes: string;
}
export interface ProblemSet { id: number; title: string; count: number }
export interface Task {
  id: number;
  plan_id: number | null;
  name: string;
  deadline: string;
  published_on: string | null;
  instruction: string;
  problems: number;
}
export interface TaskMember {
  student_no: string;
  name: string;
  cohort: string;
  verdict: string;
  evidence: string;
  observed: number;
}
