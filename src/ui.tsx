import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { X, type LucideIcon } from "lucide-react";
import { errorText } from "./api";

export type DialogSpec = {
  title: string;
  body: ReactNode;
  label?: string;
  save: (fields: FormData) => Promise<void>;
};

export function Modal({ spec, dismiss }: { spec: DialogSpec; dismiss: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => { dialog.current?.showModal(); }, []);
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    const fields = new FormData(event.currentTarget);
    setBusy(true);
    setError("");
    try {
      await spec.save(fields);
      dismiss();
    } catch (problem) {
      setError(errorText(problem));
    } finally {
      setBusy(false);
    }
  }
  return <dialog ref={dialog} aria-labelledby="dialog-title" onCancel={(event) => {
    event.preventDefault();
    if (!busy) dismiss();
  }}>
    <form id="dialog-form" onSubmit={submit}>
      <header><h2 id="dialog-title">{spec.title}</h2><button type="button" className="icon-btn" aria-label="关闭" onClick={dismiss} disabled={busy}><X size={16} /></button></header>
      <div id="dialog-body">{spec.body}</div>
      {error && <p id="dialog-error" role="alert">{error}</p>}
      <footer><button type="button" className="button" onClick={dismiss} disabled={busy}>取消</button>
        <button className="button primary" disabled={busy}>{busy ? "处理中…" : spec.label ?? "保存"}</button></footer>
    </form>
  </dialog>;
}

export function Header({ title, detail, actions, kicker }: { title: string; detail?: string; actions?: ReactNode; kicker?: string }) {
  return <header className="topbar"><div>{kicker && <small className="page-kicker">{kicker}</small>}
    <h1>{title}</h1>{detail && <p>{detail}</p>}</div>
    {actions && <div className="topbar-actions">{actions}</div>}
  </header>;
}

export function Button({ children, click, primary = false, disabled = false, icon: Icon }: {
  children: ReactNode; click: () => void; primary?: boolean; disabled?: boolean; icon?: LucideIcon;
}) {
  return <button type="button" className={primary ? "button primary" : "button"} onClick={click} disabled={disabled}>
    {Icon && <Icon size={15} aria-hidden="true" />}{children}
  </button>;
}

export function Table({ headings, rows, empty = "暂无记录。" }: {
  headings: string[];
  rows: { key: string | number; cells: ReactNode[] }[];
  empty?: string;
}) {
  if (!rows.length) return <p className="empty">{empty}</p>;
  return <div className="table-wrap"><table>
    <thead><tr>{headings.map((heading) => <th key={heading} scope="col">{heading}</th>)}</tr></thead>
    <tbody>{rows.map(({ key, cells }) => <tr key={key}>{cells.map((value, index) => <td key={index}>{value}</td>)}</tr>)}</tbody>
  </table></div>;
}

export function Field({ name, label, value, type = "text", required = false }: {
  name: string; label: string; value?: string; type?: string; required?: boolean;
}) {
  return <label className="field">{label}<input name={name} type={type} defaultValue={value} required={required} maxLength={1000} /></label>;
}

export function Choices({ name, label, values, value, change }: {
  name: string; label: string; values: (string | [string, string])[]; value?: string; change?: (value: string) => void;
}) {
  return <div className="field"><label htmlFor={`field-${name}`}>{label}</label>
    <select id={`field-${name}`} name={name} defaultValue={value} onChange={(event) => change?.(event.target.value)}>
      {values.map((item) => {
        const [key, label] = typeof item === "string" ? [item, item] : item;
        return <option key={key} value={key}>{label}</option>;
      })}
    </select>
  </div>;
}

export function Note({ name, label, value }: { name: string; label: string; value?: string }) {
  return <label className="field">{label}<textarea name={name} defaultValue={value} maxLength={4000} /></label>;
}

export function Pill({ children, tone = "" }: { children: ReactNode; tone?: string }) {
  return <span className={`pill ${tone}`}>{children}</span>;
}

export const record = (fields: FormData) => Object.fromEntries(fields);
