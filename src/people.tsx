import { useState } from "react";
import { call, useRecords } from "./api";
import { Button, Choices, Field, Header, Note, Pill, Table, record } from "./ui";
import { platforms, type Account, type Application, type Change, type Member, type RosterPreview } from "./types";
import type { PageContext } from "./workspace";

export async function openRoster(ctx: PageContext, round: number | null = null) {
  const text = await call<string | null>("read_roster_file");
  if (text === null) return;
  const args = { text, round };
  const preview = await call<RosterPreview>("import_roster", { ...args, commit: false });
  ctx.open({
    title: round ? "核对报名导入" : "核对在训名单导入",
    body: <><p>新增 {preview.added} 条，跳过已有学号 {preview.skipped} 条。</p>
      <div className="preview-list">{preview.sample.map((row) =>
        <p key={row.student_no}>{row.student_no} · {row.name}{row.cohort && ` · ${row.cohort}`}</p>)}</div></>,
    label: "确认导入",
    save: async () => {
      const result = await call<RosterPreview>("import_roster", { ...args, commit: true });
      await ctx.refresh(`已新增 ${result.added} 条，跳过 ${result.skipped} 条。`);
    },
  });
}

export function Members({ ctx }: { ctx: PageContext }) {
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState("");
  const [selected, setSelected] = useState<string | null>(null);
  const detail = ctx.data.members.find((member) => member.student_no === selected);
  const accounts = useRecords<Account>("member_accounts", detail?.student_no ?? null, "studentNo", ctx.revision);
  const history = useRecords<Change>("member_history", detail?.student_no ?? null, "studentNo", ctx.revision);
  const rows = ctx.data.members.filter((m) => (filter === "" || m.active === (filter === "active")) &&
    [m.name, m.student_no, m.cohort].some((value) => value.toLowerCase().includes(search.trim().toLowerCase())));
  function edit(member?: Member) {
    ctx.open({
      title: member ? `编辑成员 · ${member.name}` : "添加成员",
      body: <>{!member && <Field name="student_no" label="学号" required />}
        <Field name="name" label="姓名" value={member?.name} required />
        <Field name="cohort" label="分组" value={member?.cohort} />
        <Choices name="active" label="训练状态" values={["在训", "停训归档"]} value={member?.active ? "在训" : "停训归档"} />
        <Note name="reason" label="建档或训练状态变更依据" /></>,
      save: async (fields) => {
        await call("save_member", { input: {
          ...record(fields), student_no: member?.student_no ?? fields.get("student_no"),
          active: fields.get("active") === "在训",
        } });
        await ctx.refresh("成员资料已保存。");
      },
    });
  }
  function bind(member: Member) {
    ctx.open({
      title: `绑定 OJ 账号 · ${member.name}`,
      body: <><Choices name="platform" label="平台" values={platforms} />
        <Field name="handle" label="账号名或平台 ID" required />
        <p className="muted">更换同一平台的账号会保留旧账号及历史快照。</p></>,
      save: async (fields) => {
        await call("bind_account", { studentNo: member.student_no, ...record(fields) });
        await ctx.refresh("账号绑定已保存。");
      },
    });
  }
  return <>
    <Header title="成员名单" detail="维护训练名单、OJ 账号和成员变更记录。"
      actions={<><Button click={() => ctx.run(() => openRoster(ctx))}>导入在训名单</Button>
        <Button primary click={() => edit()}>添加成员</Button></>} />
    <section className="panel">
      <div className="panel-head"><div className="filters">
        <input type="search" aria-label="搜索成员" placeholder="搜索姓名、学号或分组" value={search} onChange={(e) => setSearch(e.target.value)} />
        <select aria-label="训练状态" value={filter} onChange={(e) => setFilter(e.target.value)}>
          <option value="">全部状态</option><option value="active">在训</option><option value="archive">停训归档</option>
        </select></div><span className="muted">{rows.length} 名成员</span></div>
      <Table headings={["姓名", "学号", "分组", "状态", "操作"]} empty="导入在训名单，或添加第一位成员。"
        rows={rows.map((m) => ({ key: m.student_no, cells: [
          <strong>{m.name}</strong>, m.student_no, m.cohort || "未分组", <Pill tone={m.active ? "good" : ""}>{m.active ? "在训" : "停训归档"}</Pill>,
          <div className="actions"><Button click={() => setSelected(m.student_no)}>档案</Button><Button click={() => edit(m)}>编辑</Button></div>,
        ] }))} />
    </section>
    {detail && <section className="panel">
      <div className="panel-head"><h2>{detail.name}的档案</h2>{detail.active && <div className="actions">
        <Button click={() => bind(detail)}>绑定账号</Button>
        <Button click={() => ctx.run(async () => {
          const count = await call<number | null>("import_snapshot", { studentNo: detail.student_no });
          if (count !== null) await ctx.refresh(`快照已处理，新增 ${count} 条题目记录。`);
        })}>导入训练快照</Button>
      </div>}</div>
      {accounts?.error && <p className="empty" role="alert">{accounts.error}</p>}
      <Table headings={["平台", "账号", "绑定状态", "最近快照", "逐题记录", "操作"]} empty="暂无 OJ 账号。"
        rows={(accounts?.items ?? []).map((account) => {
          const latest = account.snapshots[0];
          const ranges = latest?.starts_on && latest.ends_on ? `${latest.starts_on} 至 ${latest.ends_on}` : "覆盖区间未知";
          return { key: `${account.platform}/${account.handle}`, cells: [
            account.platform, account.handle, account.active ? "当前" : "历史", latest ?
              <>{latest.coverage} · {ranges}<br /><span className="muted" title={latest.note}>{new Date(latest.collected_at).toLocaleString()}</span></> : "暂无数据",
            latest && (latest.problem_count || (latest.coverage === "逐题" && latest.starts_on && latest.ends_on)) ? latest.problem_count : "未知",
            account.active && detail.active && ["Codeforces", "AtCoder"].includes(account.platform)
              ? <Button click={() => ctx.run(async () => {
                const count = await call<number>("sync_account", { studentNo: detail.student_no, platform: account.platform });
                await ctx.refresh(`已取得 ${count} 条公开 AC 题目记录。`);
              })}>同步公开数据</Button> : "—",
          ] };
        })} />
      <div className="panel-head"><h2>最近变更</h2></div>
      <Table headings={["时间（UTC）", "变更"]} empty={history?.error ?? "暂无变更记录。"}
        rows={(history?.items ?? []).map((item, i) => ({ key: i, cells: [item.changed_at, item.detail] }))} />
    </section>}
  </>;
}

export function Recruitment({ ctx }: { ctx: PageContext }) {
  const [selected, setSelected] = useState<number | null>(null);
  const round = ctx.data.rounds.find((item) => item.id === selected) ?? ctx.data.rounds[0];
  const entries = useRecords<Application>("list_applications", round?.id ?? null, "round", ctx.revision);
  return <>
    <Header title="招新与审核" detail="按批次导入报名名单，保留审核依据。"
      actions={<Button primary click={() => ctx.open({
        title: "创建招新批次",
        body: <><Field name="name" label="批次名称" required /><Field name="day" label="日期" type="date" value={ctx.data.today} required /></>,
        save: async (fields) => {
          const id = await call<number>("create_round", record(fields));
          await ctx.refresh("已创建招新批次。"); setSelected(id);
        },
      })}>新建批次</Button>} />
    <section className="panel">
      {round ? <>
        <div className="panel-head"><select aria-label="招新批次" value={round.id}
          onChange={(event) => setSelected(Number(event.target.value))}>
          {ctx.data.rounds.map((item) => <option key={item.id} value={item.id}>{item.day} · {item.name}</option>)}
        </select><Button click={() => ctx.run(() => openRoster(ctx, round.id))}>导入报名 CSV</Button></div>
        <Table headings={["姓名", "学号", "分组", "审核结果", "操作"]} empty={entries?.error ?? "暂无报名记录。"}
          rows={(entries?.items ?? []).map((item) => ({ key: item.id, cells: [
            item.name, item.student_no, item.cohort || "未分组",
            <Pill tone={item.outcome === "待审核" ? "pending" : item.outcome === "同意" ? "good" : ""}>{item.outcome}</Pill>,
            item.outcome !== "同意" && <Button click={() => ctx.open({
              title: `审核申请 · ${item.name}`,
              body: <><Choices name="outcome" label="审核结论" values={item.outcome === "拒绝" ? ["同意"] : ["同意", "拒绝"]} />
                <Note name="reason" label="审核依据" /></>,
              save: async (fields) => {
                await call("review_application", { id: item.id, ...record(fields) });
                await ctx.refresh("审核结论已保存。");
              },
            })}>{item.outcome === "拒绝" ? "重新审核" : "审核"}</Button>,
          ] }))} />
      </> : <p className="empty">先创建批次，再导入报名名单。</p>}
    </section>
  </>;
}
