import { useState } from "react";
import { call, useRecords } from "./api";
import { Button, Choices, Field, Header, Note, Pill, Table, record } from "./ui";
import { attendance, results, type Camp, type CampMember, type Session, type SessionMember } from "./types";
import type { PageContext } from "./workspace";

export function sessionHref(session: Session) {
  return session.camp_id === null
    ? `#sessions/${session.id}`
    : `#camps/${session.camp_id}/${session.id}`;
}

export function newSession(ctx: PageContext, existing?: Session, targetCamp?: Camp, campGroups?: string[]) {
  const camp = targetCamp ?? ctx.data.camps.find((item) => item.id === existing?.camp_id);
  const groups = Array.from(new Set(campGroups ?? ctx.data.members
    .filter((m) => m.active && m.cohort).map((m) => m.cohort))).sort();
  ctx.open({
    title: existing ? (camp ? "编辑集训日程" : "编辑训练场次") : camp ? `添加日程 · ${camp.name}` : "新建训练场次",
    body: <><Field name="title" label="训练名称" value={existing?.title} required />
      <Field name="day" label="日期" type="date" value={existing?.day ?? camp?.starts_on ?? ctx.data.today} required />
      {!existing && <Choices name="cohort" label="参训范围"
        values={[["", camp ? "全体在训集训成员" : "全体在训成员"], ...groups]} />}
      <Note name="requirement" label="训练要求" value={existing?.requirement} /></>,
    label: existing ? "保存" : camp ? "添加日程" : "创建场次",
    save: async (fields) => {
      const id = await call<number>("save_session", { id: existing?.id ?? null, input: {
        cohort: existing?.cohort ?? "", ...record(fields), camp_id: camp?.id ?? null,
      } });
      await ctx.refresh(camp ? "集训日程已保存。" : "训练场次已保存。");
      if (camp) {
        if (!existing) ctx.go(`camps/${camp.id}`);
      } else {
        ctx.go(`sessions/${id}`);
      }
    },
  });
}

function resultForm(ctx: PageContext, session: Session, member: SessionMember) {
  ctx.open({
    title: `登记结果 · ${member.name}`,
    body: <>{session.attendance_enabled && <Choices name="attendance" label="出勤" values={attendance} value={member.attendance} />}
      <Choices name="result" label="完成情况" values={results} value={member.result} />
      <Field name="score" label="成绩或证据" value={member.score} />
      <Note name="follow_up" label="跟进备注" value={member.follow_up} /></>,
    save: async (fields) => {
      await call("save_results", { id: session.id, records: [{
        attendance: member.attendance, ...record(fields), student_no: member.student_no,
      }] });
      await ctx.refresh("训练结果已保存。");
    },
  });
}

function SessionDetail({ ctx, session, camp }: { ctx: PageContext; session: Session; camp?: Camp }) {
  const [pending, setPending] = useState(false);
  const roster = useRecords<SessionMember>("session_members", session.id, "id", ctx.revision);
  const members = roster?.items ?? [];
  const count = (result: string) => members.filter((row) => row.result === result).length;
  const rows = members.filter((member) => !pending || member.result !== "已完成");
  return <section className="panel">
        <div className="panel-head"><div><h2>{session.title}</h2>
          <p className="muted">{session.day} · {camp?.name ?? "日常训练"} · {session.cohort || "全体"}</p></div>
          <div className="actions">
            {camp && <a className="button" href={`#camps/${camp.id}`}>返回日程</a>}
            <Button click={() => newSession(ctx, session, camp)}>编辑</Button>
            <Button click={() => ctx.open({
              title: "导入场次成绩",
              body: <p className="muted">请选择包含「学号」「成绩」列的 CSV。导入会更新对应成员的成绩栏，保留已记录的完成状态和备注。</p>,
              label: "选择文件并导入",
              save: async () => {
                const count = await call<number | null>("import_scores", { id: session.id });
                if (count !== null) await ctx.refresh(`已导入 ${count} 人的成绩。`);
              },
            })}>导入成绩</Button>
            <Button click={() => ctx.run(async () => {
              if (await call<boolean>("export_session", { id: session.id })) ctx.notify("已导出场次 CSV。");
            })}>导出 CSV</Button>
          </div></div>
        <p className="muted requirement">{session.requirement || "本场未填写训练要求。"}</p>
        <div className="panel-head"><span className="muted">{roster ? results.map((x) => `${x} ${count(x)}`).join(" · ") : "正在读取名单…"}</span>
          <label className="muted"><input type="checkbox" checked={pending} onChange={(e) => setPending(e.target.checked)} /> 仅显示待核对和未完成</label></div>
        <Table headings={["成员", ...(session.attendance_enabled ? ["出勤"] : []), "完成情况", "成绩", "跟进备注", "操作"]}
          empty={roster?.error ?? (pending ? "当前没有待核对或未完成的成员。" : "暂无训练记录。")}
          rows={rows.map((m) => ({ key: m.student_no, cells: [
            <><strong>{m.name}</strong><br /><span className="muted">{m.student_no} · {m.cohort || "未分组"}</span></>,
            ...(session.attendance_enabled ? [m.attendance] : []),
            <Pill tone={m.result === "已完成" ? "good" : m.result === "待核对" ? "pending" : ""}>{m.result}</Pill>,
            m.score || "—", m.follow_up || "—", <Button click={() => resultForm(ctx, session, m)}>登记</Button>,
          ] }))} />
      </section>;
}

export function Sessions({ ctx, selected }: { ctx: PageContext; selected: number }) {
  const daily = ctx.data.sessions.filter((session) => session.camp_id === null);
  const session = daily.find((item) => item.id === selected) ?? daily[0];
  return <>
    <Header title="训练场次" detail="查看日常训练的结果和待跟进事项。"
      actions={<Button primary click={() => newSession(ctx)}>新建日常训练</Button>} />
    {session ? <div className="sessions">
      <div className="panel session-list">{daily.map((item) => <a key={item.id} href={sessionHref(item)}
        aria-current={item.id === session.id ? "true" : undefined}><strong>{item.title}</strong>
        <span>{item.day} · {item.cohort || "全体"}</span></a>)}</div>
      <SessionDetail ctx={ctx} session={session} />
    </div> : <section className="panel"><p className="empty">没有日常训练场次。</p></section>}
  </>;
}

function CampFields({ ctx }: { ctx: PageContext }) {
  const [mode, setMode] = useState("线上");
  const members = ctx.data.members.filter((member) => member.active);
  return <>
    <Field name="name" label="集训名称" required />
    <div className="field-pair"><Field name="starts_on" label="开始日期" type="date" value={ctx.data.today} required />
      <Field name="ends_on" label="结束日期" type="date" value={ctx.data.today} required /></div>
    <Choices name="mode" label="训练方式" values={["线上", "线下", "混合"]} value="线上" change={setMode} />
    {mode !== "线上" && <label><input type="checkbox" name="attendance" /> 手工记录线下考勤</label>}
    <fieldset className="checklist"><legend>参训名单</legend>{members.map((m) => <label key={m.student_no}>
      <input name="student_nos" type="checkbox" value={m.student_no} defaultChecked /> {m.name} · {m.cohort || m.student_no}
    </label>)}</fieldset>
  </>;
}

export function Camps({ ctx, selected, sessionId }: { ctx: PageContext; selected: number; sessionId?: number }) {
  const camp = ctx.data.camps.find((item) => item.id === selected) ?? ctx.data.camps[0];
  const roster = useRecords<CampMember>("camp_members", camp?.id ?? null, "id", ctx.revision);
  const members = ctx.data.members.filter((member) => member.active);
  function createCamp() {
    ctx.open({
      title: "新建集训",
      body: <CampFields ctx={ctx} />,
      label: "创建集训",
      save: async (fields) => {
        const id = await call<number>("create_camp", { input: {
          ...record(fields), attendance: fields.has("attendance"), student_nos: fields.getAll("student_nos"),
        } });
        await ctx.refresh("集训已创建。"); ctx.go(`camps/${id}`);
      },
    });
  }
  const calendar = ctx.data.sessions.filter((item) => item.camp_id === camp?.id).slice().reverse();
  const detail = calendar.find((item) => item.id === sessionId);
  const useAttendance = camp?.mode !== "线上" && !!camp?.attendance;
  return <>
    <Header title="集训管理"
      actions={<Button primary click={createCamp} disabled={!members.length}>新建集训</Button>} />
    {camp ? <div className="sessions">
      <div className="panel session-list">{ctx.data.camps.map((item) => <a key={item.id} href={`#camps/${item.id}`}
        aria-current={item.id === camp.id ? "true" : undefined}><strong>{item.name}</strong><span>{item.starts_on} · {item.mode}</span></a>)}</div>
      <div>
        <section className="panel panel-copy"><div className="page-head camp-heading">
          <div><h2>{camp.name}</h2><p>{camp.starts_on} 至 {camp.ends_on} · {camp.mode} · {camp.archived ? "已归档" : "未归档"}</p></div>
          <div className="actions"><Button disabled={camp.archived} click={() => newSession(
            ctx, undefined, camp, roster?.items.map((member) => member.cohort).filter(Boolean) ?? [],
          )}>添加日程</Button>
            <Button click={() => ctx.run(async () => {
              if (await call<boolean>("export_camp", { id: camp.id })) ctx.notify("已导出集训 CSV。");
            })}>导出集训</Button></div>
        </div><p className="requirement camp-summary">{camp.summary || "暂无集训总结。"}</p>
          <Button click={() => ctx.open({
            title: "集训总结与归档",
            body: <><Note name="summary" label="总结" value={camp.summary} />
              <label><input type="checkbox" name="archived" defaultChecked={camp.archived} /> 将此集训归档</label></>,
            save: async (fields) => {
              await call("finish_camp", { id: camp.id, summary: fields.get("summary"), archived: fields.has("archived") });
              await ctx.refresh("集训总结已保存。");
            },
          })}>编辑总结</Button>
        </section>
        {detail ? <SessionDetail key={detail.id} ctx={ctx} session={detail} camp={camp} /> :
          <section className="panel"><div className="panel-head"><h2>训练日程</h2></div>
          <Table headings={["日期", "训练", "分组", "要求"]} empty="尚未安排场次。"
            rows={calendar.map((item) => ({ key: item.id, cells: [
              item.day,<a href={sessionHref(item)}>{item.title}</a>,item.cohort || "全体",item.requirement || "—",
            ] }))} />
        </section>}
        <section className="panel"><div className="panel-head"><h2>参训名单{useAttendance && "与手工考勤"}</h2></div>
          <Table headings={["成员", "分组", ...(useAttendance ? ["到场", "缺席", "请假", "未登记"] : [])]}
            empty={roster?.error ?? "暂无参训成员。"}
            rows={(roster?.items ?? []).map((m) => ({ key: m.student_no, cells: [
              <>{m.name}<br /><span className="muted">{m.student_no}</span></>, m.cohort || "未分组",
              ...(useAttendance ? [m.present, m.absent, m.leave, m.unknown] : []),
            ] }))} />
        </section>
      </div>
    </div> : <section className="panel"><p className="empty">{members.length ? "创建第一期集训并选择参训成员。" : "请先从成员名单添加在训成员。"}</p></section>}
  </>;
}
