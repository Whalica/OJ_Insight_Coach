import { useState } from "react";
import { call, useRecords } from "./api";
import { Button, Choices, Field, Header, Note, Pill, Table, record } from "./ui";
import { results, type Plan, type TaskMember } from "./types";
import type { PageContext } from "./workspace";

export function Planning({ ctx }: { ctx: PageContext }) {
  const { plans, sets, tasks } = ctx.data.planning;
  const [selected, setSelected] = useState<number | null>(null);
  const active = ctx.data.members.filter((member) => member.active);
  const task = tasks.find((item) => item.id === selected) ?? tasks[0];
  const enrolled = useRecords<TaskMember>("task_members", task?.id ?? null, "id", ctx.revision);
  function edit(plan?: Plan) {
    const parents = plans.filter((p) => p.parent_id === null && p.id !== plan?.id);
    ctx.open({
      title: plan ? "编辑训练计划" : "新建训练计划",
      body: <><Field name="name" label="计划名称" value={plan?.name} required />
        <div className="field-pair"><Field name="starts_on" label="开始日期" type="date" value={plan?.starts_on ?? ctx.data.today} required />
          <Field name="ends_on" label="结束日期" type="date" value={plan?.ends_on ?? ctx.data.today} required /></div>
        <Choices name="parent_id" label="所属整体计划" value={plan?.parent_id?.toString() ?? ""}
          values={[["", "独立计划"], ...parents.map((p): [string, string] => [String(p.id), p.name])]} />
        <Choices name="student_no" label="培养对象" value={plan?.student_no ?? ""}
          values={[["", "团队通用"], ...ctx.data.members.map((m): [string, string] => [m.student_no, `${m.name} · ${m.student_no}`])]} />
        <Choices name="status" label="状态" value={plan?.status ?? "草稿"} values={["草稿", "执行中", "完成", "归档"]} />
        <Note name="goal" label="训练目标" value={plan?.goal} /><Note name="notes" label="补充与回看记录" value={plan?.notes} /></>,
      save: async (fields) => {
        await call("save_plan", { plan: {
          ...record(fields), id: plan?.id ?? null,
          parent_id: Number(fields.get("parent_id")) || null, student_no: fields.get("student_no") || null,
        } });
        await ctx.refresh("训练计划已保存。");
      },
    });
  }
  function newTask() {
    ctx.open({
      title: "分配训练任务",
      body: <><Field name="name" label="任务名称" required />
        <div className="field-pair"><Field name="published_on" label="实际发布日期（可空）" type="date" />
          <Field name="deadline" label="截止日期" type="date" value={ctx.data.today} required /></div>
        <Choices name="plan_id" label="关联计划" values={[["","独立任务"], ...plans.map((p): [string, string] => [String(p.id), p.name])]} />
        <Choices name="set_id" label="关联题单" values={[["","无题单"], ...sets.map((s): [string, string] => [String(s.id), `${s.title} · ${s.count} 题`])]} />
        <Note name="instruction" label="训练内容或说明" />
        <fieldset className="checklist"><legend>分配给在训成员</legend>
          {active.map((m) => <label key={m.student_no}><input name="student_nos" type="checkbox" value={m.student_no} />
            {m.name} · {m.cohort || m.student_no}</label>)}
        </fieldset></>,
      label: "创建任务",
      save: async (fields) => {
        const id = await call<number>("create_task", { input: {
          ...record(fields), plan_id: Number(fields.get("plan_id")) || null,
          set_id: Number(fields.get("set_id")) || null, published_on: fields.get("published_on") || null,
          student_nos: fields.getAll("student_nos"),
        } });
        await ctx.refresh("训练任务已创建。"); setSelected(id);
      },
    });
  }
  return <>
    <Header title="训练计划" detail="保存阶段目标，分配题单或线下训练任务。"
      actions={<Button primary click={() => edit()}>新建计划</Button>} />
    <section className="panel"><div className="panel-head"><h2>计划</h2></div>
      <Table headings={["名称", "日期", "状态", "目标", "操作"]}
        rows={plans.map((p) => ({ key: p.id, cells: [
          <><strong>{p.name}</strong><br /><span className="muted">{plans.find((x) => x.id === p.parent_id)?.name ?? (p.student_no ? "个人计划" : "整体计划")}</span></>,
          `${p.starts_on} 至 ${p.ends_on}`, p.status, p.goal || "—", <Button click={() => edit(p)}>编辑</Button>,
        ] }))} />
    </section>
    <section className="panel"><div className="panel-head"><h2>题单</h2><Button click={() => ctx.run(async () => {
      const title = await call<string | null>("import_problem_set");
      if (title !== null) await ctx.refresh(`已导入题单「${title}」。`);
    })}>导入 OJI 题单</Button></div>
      <Table headings={["题单名称", "题目数"]} rows={sets.map((s) => ({ key: s.id, cells: [s.title, s.count] }))} />
    </section>
    <section className="panel"><div className="panel-head"><h2>任务进度</h2>
      <div className="actions">
        {task && <select aria-label="选择训练任务" value={task.id} onChange={(e) => setSelected(Number(e.target.value))}>
          {tasks.map((item) => <option key={item.id} value={item.id}>{item.deadline} · {item.name}</option>)}
        </select>}
        <Button primary click={newTask} disabled={!active.length}>分配任务</Button>
      </div></div>
      {task && <p className="requirement muted">发布 {task.published_on ?? "未登记"} · 截止 {task.deadline}{task.instruction && ` · ${task.instruction}`}</p>}
      <Table headings={["成员", "可核对的 AC", "人工确认", "依据", "操作"]} empty={enrolled?.error ?? "暂无任务记录。"}
        rows={(enrolled?.items ?? []).map((m) => ({ key: m.student_no, cells: [
          <>{m.name}<br /><span className="muted">{m.student_no}</span></>,
          task.problems ? (m.observed ? `${m.observed} / ${task.problems}` : "未知") : "—",
          <Pill tone={m.verdict === "已完成" ? "good" : m.verdict === "待核对" ? "pending" : ""}>{m.verdict}</Pill>,
          m.evidence || "—",
          <Button click={() => ctx.open({
            title: `核对任务 · ${m.name}`,
            body: <><Choices name="verdict" label="完成情况" values={results} value={m.verdict} />
              <Note name="evidence" label="核对依据" value={m.evidence} /></>,
            save: async (fields) => {
              await call("review_task", { id: task.id, studentNo: m.student_no, ...record(fields) });
              await ctx.refresh("任务结论已保存。");
            },
          })}>核对</Button>,
        ] }))} />
    </section>
  </>;
}
