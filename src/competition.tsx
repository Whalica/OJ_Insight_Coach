import { call, useRecords } from "./api";
import { Button, Choices, Field, Header, Note, Pill, Table, record } from "./ui";
import type { EventEntry, EventRecord, Team, TeamMember } from "./types";
import type { PageContext } from "./workspace";

export function Teams({ ctx, selected }: { ctx: PageContext; selected: number }) {
  const teams = ctx.data.competition.teams;
  const team = teams.find((t) => t.id === selected) ?? teams[0];
  const roster = useRecords<TeamMember>("team_members", team?.id ?? null, "id", ctx.revision);
  const current = new Set(roster?.items.filter((m) => m.ends_on === null).map((m) => m.student_no));
  function edit(item?: Team) {
    ctx.open({
      title: item ? "编辑队伍" : "新建队伍",
      body: <><Field name="name" label="队名" value={item?.name} required />
        <Choices name="state" label="队伍状态" values={["筹备", "有效", "归档"]} value={item?.state ?? "筹备"} />
        <Note name="notes" label="队伍备注" value={item?.notes} /></>,
      save: async (fields) => {
        const id = await call<number>("save_team", { team: { id: item?.id ?? null, ...record(fields) } });
        await ctx.refresh("队伍已保存。"); ctx.go(`teams/${id}`);
      },
    });
  }
  return <>
    <Header title="队伍管理" detail="管理长期阵容，并保留队员的入队和离队日期。"
      actions={<Button primary click={() => edit()}>新建队伍</Button>} />
    {team ? <div className="sessions">
      <div className="panel session-list">{teams.map((item) => <a key={item.id} href={`#teams/${item.id}`}
        aria-current={item.id === team.id ? "true" : undefined}><strong>{item.name}</strong><span>{item.state}</span></a>)}</div>
      <section className="panel"><div className="panel-head"><div><h2>{team.name}</h2><p className="muted">{team.state}</p></div>
        <div className="actions"><Button click={() => edit(team)}>编辑</Button>
          <Button disabled={!roster || !!roster.error || team.state === "归档"} click={() => ctx.open({
            title: "调整阵容",
            body: <><Field name="day" label="生效日期" type="date" value={ctx.data.today} required />
              <fieldset className="checklist"><legend>调整后的队员</legend>
                {ctx.data.members.filter((m) => m.active || current.has(m.student_no)).map((m) => <label key={m.student_no}>
                  <input type="checkbox" name="student_nos" value={m.student_no} defaultChecked={current.has(m.student_no)} />
                  {m.name} · {m.student_no}{!m.active && " · 已停训"}
                </label>)}</fieldset></>,
            save: async (fields) => {
              await call("change_team_roster", { id: team.id, day: fields.get("day"), studentNos: fields.getAll("student_nos") });
              await ctx.refresh("阵容已更新，原队员的有效区间已保留。");
            },
          })}>调整阵容</Button></div></div>
        {team.notes && <p className="requirement muted">{team.notes}</p>}
        <Table headings={["选手", "入队", "离队", "当前培养状态"]} empty={roster?.error ?? "暂无队员。"}
          rows={(roster?.items ?? []).map((m) => ({ key: `${m.student_no}/${m.starts_on}/${m.ends_on}`, cells: [
            <>{m.name}<br /><span className="muted">{m.student_no}</span></>, m.starts_on, m.ends_on || "在队", m.active ? "在训" : "停训",
          ] }))} />
      </section></div> : <section className="panel"><p className="empty">暂无队伍。</p></section>}
  </>;
}

export function Events({ ctx, selected }: { ctx: PageContext; selected: number }) {
  const { teams, events } = ctx.data.competition;
  const event = events.find((item) => item.id === selected) ?? events[0];
  const entries = useRecords<EventEntry>("event_entries", event?.id ?? null, "id", ctx.revision);
  function edit(item?: EventRecord) {
    ctx.open({
      title: item ? "编辑赛事" : "录入赛事",
      body: <><Field name="name" label="赛事名称" value={item?.name} required />
        <Field name="day" label="比赛日期" type="date" value={item?.day ?? ctx.data.today} required />
        <Choices name="category" label="赛种" values={["通用赛事", "XCPC 网络赛", "XCPC 赛站"]} value={item?.category} />
        <Field name="location" label="地点或线上平台" value={item?.location} />
        <Field name="url" label="官方地址" value={item?.url} />
        <Note name="notes" label="准备事项与备注" value={item?.notes} /></>,
      save: async (fields) => {
        const id = await call<number>("save_event", { event: { id: item?.id ?? null, ...record(fields) } });
        await ctx.refresh("赛事已保存。"); ctx.go(`events/${id}`);
      },
    });
  }
  function addEntry() {
    if (!event) return;
    ctx.open({
      title: "添加赛事报名记录",
      body: <><p className="muted">选择一位在训选手或一支有效队伍。保存时会记录当时的实际报名名单。</p>
        <Choices name="team_id" label="队伍" values={[["", "不选队伍"], ...teams.filter((t) => t.state === "有效").map((t): [string, string] => [String(t.id), t.name])]} />
        <Choices name="student_no" label="个人" values={[["", "不选个人"], ...ctx.data.members.filter((m) => m.active).map((m): [string, string] =>
          [m.student_no, `${m.name} · ${m.student_no}`])]} /></>,
      label: "保存报名记录",
      save: async (fields) => {
        await call("add_event_entry", { eventId: event.id, teamId: Number(fields.get("team_id")) || null,
          studentNo: fields.get("student_no") || null });
        await ctx.refresh("已保存本地报名记录。");
      },
    });
  }
  function update(entry: EventEntry) {
    const status = entry.status;
    ctx.open({
      title: `更新赛事记录 · ${entry.label}`,
      body: <><Choices name="application" label="官方报名状态" values={["准备中", "已提交", "官方确认", "取消"]} value={status.application} />
        <Choices name="competed" label="实际参赛" values={["未登记", "已参赛", "未参赛"]} value={status.competed} />
        <div className="field-pair"><Field name="fee_due" label="应缴（最小货币单位）" type="number" value={String(status.fee_due)} required />
          <Field name="fee_paid" label="实缴（最小货币单位）" type="number" value={String(status.fee_paid)} required /></div>
        <Field name="currency" label="币种（例如 CNY）" value={status.currency} required />
        <Field name="result" label="成绩或名次" value={status.result} /><Field name="award" label="奖项" value={status.award} />
        <Note name="review" label="复盘记录" value={status.review} /></>,
      save: async (fields) => {
        await call("update_event_entry", { id: entry.id, status: { ...record(fields),
          fee_due: Number(fields.get("fee_due")), fee_paid: Number(fields.get("fee_paid")),
          currency: String(fields.get("currency")).trim().toUpperCase(),
        } });
        await ctx.refresh("赛事记录已更新。");
      },
    });
  }
  return <>
    <Header title="赛事管理" detail="记录报名、参赛、费用、成绩和复盘。"
      actions={<Button primary click={() => edit()}>录入赛事</Button>} />
    {event ? <div className="sessions">
      <div className="panel session-list">{events.map((item) => <a key={item.id} href={`#events/${item.id}`}
        aria-current={item.id === event.id ? "true" : undefined}><strong>{item.name}</strong><span>{item.day} · {item.category}</span></a>)}</div>
      <section className="panel"><div className="panel-head"><div><h2>{event.name}</h2>
        <p className="muted">{event.day} · {event.category}{event.location && ` · ${event.location}`}</p></div>
        <div className="actions"><Button click={() => edit(event)}>编辑赛事</Button><Button click={addEntry}>添加报名</Button>
          <Button click={() => ctx.run(async () => {
            if (await call<boolean>("export_event", { id: event.id })) ctx.notify("已导出赛事名单。");
          })}>导出名单</Button></div></div>
        {event.url && <p className="requirement muted">{event.url}</p>}
        {event.notes && <p className="requirement muted">{event.notes}</p>}
        <Table headings={["报名及名单", "官方状态", "实际参赛", "成绩与奖项", "操作"]}
          empty={entries?.error ?? "暂无报名记录。"}
          rows={(entries?.items ?? []).map((item) => ({ key: item.id, cells: [
            <><strong>{item.label}</strong><br /><span className="muted">{item.roster.map((m) => m.name).join("、")}</span></>,
            <Pill tone={item.status.application === "官方确认" ? "good" : "pending"}>{item.status.application}</Pill>,
            item.status.competed, [item.status.result, item.status.award].filter(Boolean).join(" · ") || "—",
            <Button click={() => update(item)}>登记</Button>,
          ] }))} />
      </section>
    </div> : <section className="panel"><p className="empty">暂无赛事记录。</p></section>}
  </>;
}
