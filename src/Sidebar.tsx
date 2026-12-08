import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  CalendarDays, ChevronRight, Dumbbell, LayoutDashboard, ListChecks,
  PanelLeftClose, PanelLeftOpen, Settings2, TableProperties, Tent, Trophy, UserRoundCheck, Users,
  type LucideIcon,
} from "lucide-react";
import logo from "./assets/branding/coach-mark.png";

const groups = [
  { title: "成员", icon: Users, items: [
    { page: "members", title: "成员名单", icon: Users },
    { page: "recruitment", title: "招新审核", icon: UserRoundCheck },
  ] },
  { title: "训练中心", icon: Dumbbell, items: [
    { page: "sessions", title: "训练场次", icon: CalendarDays },
    { page: "planning", title: "训练计划", icon: ListChecks },
    { page: "camps", title: "集训管理", icon: Tent },
  ] },
  { title: "竞赛", icon: TableProperties, items: [
    { page: "teams", title: "队伍管理", icon: Users },
    { page: "events", title: "赛事管理", icon: Trophy },
  ] },
] as const;

export const pages = ["overview", "data", ...groups.flatMap((group) => group.items.map((item) => item.page))];

function FlyoutGroup({ group, page, collapsed, visible, change }: {
  group: typeof groups[number]; page: string; collapsed: boolean; visible: boolean;
  change: (show: boolean) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const timer = useRef<number>();
  const pointerInside = useRef(false);
  const [position, setPosition] = useState({ left: 0, top: 0 });
  const labelId = `nav-group-${group.items[0].page}`;
  const active = group.items.some((item) => item.page === page);
  const clear = () => window.clearTimeout(timer.current);
  const open = () => { clear(); pointerInside.current = true; change(true); };
  const closeSoon = () => {
    pointerInside.current = false;
    clear();
    timer.current = window.setTimeout(() => change(false), 300);
  };
  useEffect(() => () => window.clearTimeout(timer.current), []);
  useLayoutEffect(() => {
    if (!visible || !host.current || !popup.current) return;
    const anchor = host.current;
    const panel = popup.current;
    const reposition = () => {
      const rect = anchor.getBoundingClientRect();
      setPosition({
        left: Math.max(8, Math.min(rect.right, window.innerWidth - panel.offsetWidth - 8)),
        top: Math.max(8, Math.min(rect.top, window.innerHeight - panel.offsetHeight - 8)),
      });
    };
    reposition();
    window.addEventListener("resize", reposition);
    window.addEventListener("scroll", reposition, true);
    return () => {
      window.removeEventListener("resize", reposition);
      window.removeEventListener("scroll", reposition, true);
    };
  }, [visible, collapsed]);

  function blurred(next: EventTarget | null) {
    if (!pointerInside.current && !(next instanceof Node && (host.current?.contains(next) || popup.current?.contains(next)))) {
      change(false);
    }
  }
  return <div className="nav-flyout-host" ref={host} onMouseEnter={open} onMouseLeave={closeSoon}
    onBlur={(event) => blurred(event.relatedTarget)}>
    <button type="button" className={`nav-flyout-trigger${visible ? " open" : ""}${active ? " active" : ""}`}
      ref={trigger} aria-expanded={visible} aria-controls={labelId} aria-label={group.title} title={collapsed ? group.title : undefined}
      onClick={() => { clear(); change(true); }}
      onKeyDown={(event) => {
        if (event.key === "Escape") { clear(); change(false); }
        if (event.key === "ArrowDown" || (visible && event.key === "Tab" && !event.shiftKey)) {
          event.preventDefault(); change(true);
          window.requestAnimationFrame(() => popup.current?.querySelector("a")?.focus());
        }
      }}>
      <group.icon size={17} /><span className="nav-label">{group.title}</span>
      <ChevronRight className="nav-flyout-chevron" size={14} />
    </button>
    {visible && createPortal(<div id={labelId} className="nav-flyout" ref={popup} style={position}
      onMouseEnter={() => { clear(); pointerInside.current = true; }} onMouseLeave={closeSoon}
      onBlur={(event) => blurred(event.relatedTarget)}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          clear(); pointerInside.current = false; change(false); trigger.current?.focus();
        }
      }}>
      <div className="nav-flyout-title">{group.title}</div>
      {group.items.map((item) => <NavLink key={item.page} page={item.page} name={item.title}
        icon={item.icon} selected={page} activate={() => { if (!pointerInside.current) change(false); }} />)}
    </div>, document.body)}
  </div>;
}

function NavLink({ page, name, icon: Icon, selected, activate }: {
  page: string; name: string; icon: LucideIcon; selected: string; activate?: () => void;
}) {
  return <a href={`#${page}`} className={selected === page ? "active" : undefined}
    aria-current={selected === page ? "page" : undefined} aria-label={name} title={name} onClick={activate}>
    <Icon size={17} /><span className="nav-label">{name}</span>
  </a>;
}

export function Sidebar({ page, collapsed, toggle }: { page: string; collapsed: boolean; toggle: () => void }) {
  const [current, setCurrent] = useState<string | null>(null);
  return <aside className={`sidebar${collapsed ? " collapsed" : ""}`}>
    <div className="sidebar-head">
      <a href="#overview" className="brand" aria-label="OJ Insight Coach" onClick={() => setCurrent(null)}>
        <span className="brand-mark"><img src={logo} alt="" /></span>
        <span className="brand-copy">
          <strong className="brand-product" lang="en">OJ Insight</strong>
          <span className="brand-coach" lang="en">Coach</span>
        </span>
      </a>
      <button type="button" className="sidebar-toggle" onClick={() => { setCurrent(null); toggle(); }}
        aria-label={collapsed ? "展开侧栏" : "收起侧栏"} title={collapsed ? "展开侧栏" : "收起侧栏"}>
        {collapsed ? <PanelLeftOpen size={16} /> : <PanelLeftClose size={16} />}
      </button>
    </div>
    <nav aria-label="主导航">
      <NavLink page="overview" name="工作台" icon={LayoutDashboard} selected={page} activate={() => setCurrent(null)} />
      {groups.map((group) => <FlyoutGroup key={group.title} group={group} page={page} collapsed={collapsed}
        visible={current === group.title}
        change={(show) => setCurrent((previous) => show ? group.title : previous === group.title ? null : previous)} />)}
      <div className="nav-title" lang="en">TOOLS</div>
      <NavLink page="data" name="设置" icon={Settings2} selected={page} activate={() => setCurrent(null)} />
    </nav>
  </aside>;
}
