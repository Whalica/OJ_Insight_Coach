import { useCallback, useEffect, useState } from "react";
import { Archive, ArrowUpRight, CalendarDays, ClipboardCheck, Database, Download, Flag, Plus, SunMoon, Upload, Users } from "lucide-react";
import { call, errorText, useRecords } from "./api";
import { Members, Recruitment } from "./people";
import { Camps, newSession, sessionHref, Sessions } from "./training";
import { Planning } from "./planning";
import { Events, Teams } from "./competition";
import { Sidebar, pages } from "./Sidebar";
import { Button, type DialogSpec, Header, Modal, Table } from "./ui";
import type { SessionMember, Workspace } from "./types";

export interface PageContext {
  data: Workspace;
  revision: number;
  open: (spec: DialogSpec) => void;
  refresh: (message?: string) => Promise<void>;
  run: (job: () => Promise<unknown>) => void;
  go: (route: string) => void;
  notify: (message: string) => void;
}

const themes = [["dark", "深色"], ["gray", "灰色"], ["light", "浅色"]] as const;
const fontSizes = [["normal", "标准"], ["large", "大"], ["xlarge", "特大"]] as const;
type Theme = typeof themes[number][0];
type FontSize = typeof fontSizes[number][0];

function usePreference<T extends string>(key: string, choices: readonly (readonly [T, string])[], fallback: T) {
  const [value, setValue] = useState<T>(() => choices.find(([id]) => id === localStorage.getItem(key))?.[0] ?? fallback);
  useEffect(() => { localStorage.setItem(key, value); }, [key, value]);
  return [value, setValue] as const;
}

function Overview({ ctx }: { ctx: PageContext }) {
  const latest = ctx.data.sessions[0];
  const roster = useRecords<SessionMember>("session_members", latest?.id ?? null, "id", ctx.revision);
  const active = ctx.data.members.filter((member) => member.active).length;
  const counts = [
    { label: "在训成员", value: active, icon: Users, route: "members" },
    { label: "训练场次", value: ctx.data.sessions.length, icon: CalendarDays, route: "sessions" },
    { label: "集训", value: ctx.data.camps.filter((item) => !item.archived).length, icon: Flag, route: "camps" },
  ];
  const pending = roster?.error ? null : roster?.items.filter((member) => member.result !== "已完成").length;
  return <>
    <Header title="工作台" kicker={ctx.data.today} detail="查看团队训练进度和需要跟进的成员。"
      actions={<Button primary icon={Plus} click={() => active ? newSession(ctx) : ctx.go("members")}>
        {active ? "新建训练" : "添加成员"}</Button>} />
    <section className="today-block">
      <div className="today-copy">
        <small className="page-kicker">最近场次</small>
        <h2>{latest?.title ?? "暂无训练场次"}</h2>
        {latest ? <>
          <p>{latest.day} · {latest.cohort || "全体"}</p>
          <p className="today-status"><ClipboardCheck size={14} /><span>{pending == null ? "跟进状态待获取" : `${pending} 人待核对或未完成`}</span></p>
          <a className="button" href={sessionHref(latest)}>查看本场训练 <ArrowUpRight size={14} /></a>
        </> : <p>成员名单就绪后，可以创建第一场训练。</p>}
      </div>
      <div className="today-grid">{counts.map(({ label, value, icon: Icon, route }) => <a key={route} href={`#${route}`} className="today-card">
        <Icon size={18} /><strong>{value}</strong><span>{label}</span>
      </a>)}</div>
    </section>
    <section className="panel"><div className="panel-head"><h2>最近训练</h2>
      <a className="button" href="#sessions">查看全部场次 <ArrowUpRight size={14} /></a></div>
      <Table headings={["训练", "日期", "范围", "训练要求"]} empty="添加在训成员后即可创建第一场训练。"
        rows={ctx.data.sessions.slice(0, 8).map((item) => ({ key: item.id, cells: [
          <a href={sessionHref(item)}>{item.title}</a>, item.day, item.cohort || "全体", item.requirement || "—",
        ] }))} />
    </section>
  </>;
}

function Preferences<T extends string>({ label, options, value, change }: {
  label: string; options: readonly (readonly [T, string])[]; value: T; change: (value: T) => void;
}) {
  return <div className="preference-row"><strong>{label}</strong>
    <div className="preference-choices" role="group" aria-label={label}>
      {options.map(([id, text]) => <button type="button" key={id} className={id === value ? "active" : undefined}
        aria-pressed={id === value} onClick={() => change(id)}>{text}</button>)}
    </div>
  </div>;
}

function DataPage({ ctx, theme, setTheme, fontSize, setFontSize }: {
  ctx: PageContext; theme: Theme; setTheme: (theme: Theme) => void;
  fontSize: FontSize; setFontSize: (size: FontSize) => void;
}) {
  const [appearance, setAppearance] = useState(false);
  return <>
    <Header title="设置" />
    <div className="settings-tabs" role="group" aria-label="设置页面">
      <button className={!appearance ? "active" : undefined} aria-pressed={!appearance} onClick={() => setAppearance(false)}>数据与备份</button>
      <button className={appearance ? "active" : undefined} aria-pressed={appearance} onClick={() => setAppearance(true)}>个性化</button>
    </div>
    {appearance ? <section className="panel">
      <header className="preference-heading"><SunMoon size={18} /><h2>外观</h2></header>
      <Preferences label="主题" options={themes} value={theme} change={setTheme} />
      <Preferences label="界面字号" options={fontSizes} value={fontSize} change={setFontSize} />
    </section> : <>
      <section className="panel panel-copy">
        <header className="preference-heading"><Database size={18} /><h2>本机主档</h2></header>
        <code className="storage-path">{ctx.data.database_path}</code>
        <p className="muted">同一个 Windows 用户从不同解压目录启动新版时，都会打开这份主档。</p>
      </section>
      <section className="panel panel-copy">
        <header className="preference-heading"><Archive size={18} /><h2>主档备份</h2></header>
        <p className="muted">备份包含成员、招新、训练记录、集训和 OJ 快照。恢复前会保留当前主档副本。</p>
        <div className="actions">
          <Button primary icon={Download} click={() => ctx.run(async () => {
            if (await call<boolean>("backup")) ctx.notify("完整备份已保存。");
          })}>保存完整备份</Button>
          <Button icon={Upload} click={() => ctx.open({
            title: "恢复本地主档", label: "选择备份并恢复",
            body: <p>恢复将用备份内容替换当前主档，应用会先保存当前主档的副本。</p>,
            save: async () => {
              const result = await call<string | null>("restore");
              if (result !== null) await ctx.refresh(`已恢复主档，恢复前副本：${result}`);
            },
          })}>恢复备份</Button>
        </div>
      </section>
    </>}
  </>;
}

export default function App() {
  const [route, setRoute] = useState(location.hash.slice(1));
  const [data, setData] = useState<Workspace>();
  const [revision, setRevision] = useState(0);
  const [dialog, setDialog] = useState<DialogSpec>();
  const [notice, setNotice] = useState<{ message: string; sequence: number }>();
  const [startupError, setStartupError] = useState("");
  const [theme, setTheme] = usePreference("coach.theme", themes, "dark");
  const [fontSize, setFontSize] = usePreference("coach.fontSize", fontSizes, "normal");
  const [sidebar, setSidebar] = usePreference("coach.sidebar", [["open", "展开"], ["collapsed", "折叠"]] as const, "open");
  useEffect(() => { document.documentElement.dataset.theme = theme; }, [theme]);
  useEffect(() => { document.documentElement.dataset.fontSize = fontSize; }, [fontSize]);
  const go = (next: string) => { location.hash = next; };
  const notify = useCallback((message: string) => {
    setNotice((prev) => ({ message, sequence: (prev?.sequence ?? 0) + 1 }));
  }, []);
  const refresh = useCallback(async (message?: string) => {
    setData(await call<Workspace>("workspace"));
    setRevision((value) => value + 1);
    if (message) notify(message);
  }, [notify]);
  const start = useCallback(async () => {
    setStartupError("");
    try { await refresh(); }
    catch (error) { setStartupError(errorText(error)); }
  }, [refresh]);
  useEffect(() => { void start(); }, [start]);
  useEffect(() => {
    const update = () => setRoute(location.hash.slice(1));
    window.addEventListener("hashchange", update);
    return () => window.removeEventListener("hashchange", update);
  }, []);
  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(undefined), 5500);
    return () => window.clearTimeout(timer);
  }, [notice]);

  const [pageName, identifier, detail] = route.split("/");
  const legacyCamp = pageName === "sessions"
    ? data?.sessions.find((item) => item.id === Number(identifier))?.camp_id : null;
  const page = legacyCamp ? "camps" : pages.includes(pageName) ? pageName : "overview";
  const run = (job: () => Promise<unknown>) => { void job().catch((error) => notify(errorText(error))); };
  let content = startupError ? <><Header title="无法打开工作区" detail={startupError} />
    <Button click={() => { void start(); }}>重试</Button></> : <p className="empty">正在打开工作区…</p>;
  if (data) {
    const ctx: PageContext = { data, revision, open: setDialog, refresh, run, go, notify };
    switch (page) {
      case "members": content = <Members ctx={ctx} />; break;
      case "recruitment": content = <Recruitment ctx={ctx} />; break;
      case "sessions": content = <Sessions key={identifier} ctx={ctx} selected={Number(identifier)} />; break;
      case "planning": content = <Planning ctx={ctx} />; break;
      case "camps": content = <Camps ctx={ctx} selected={legacyCamp ?? Number(identifier)}
        sessionId={Number(legacyCamp ? identifier : detail)} />; break;
      case "teams": content = <Teams ctx={ctx} selected={Number(identifier)} />; break;
      case "events": content = <Events ctx={ctx} selected={Number(identifier)} />; break;
      case "data": content = <DataPage ctx={ctx} theme={theme} setTheme={setTheme} fontSize={fontSize} setFontSize={setFontSize} />; break;
      default: content = <Overview ctx={ctx} />;
    }
  }
  return <>
    <div className={`app-shell${sidebar === "collapsed" ? " sidebar-collapsed" : ""}`}>
      <Sidebar page={page} collapsed={sidebar === "collapsed"} toggle={() => setSidebar(sidebar === "collapsed" ? "open" : "collapsed")} />
      <main className="main" aria-busy={!data && !startupError}>{content}</main>
    </div>
    {notice && <div className="toast" role="status">{notice.message}</div>}
    {dialog && <Modal spec={dialog} dismiss={() => setDialog(undefined)} />}
  </>;
}
