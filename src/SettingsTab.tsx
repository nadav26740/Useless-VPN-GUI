import { useEffect, useState } from "react";
import { api, errorText } from "./api";

type Control = "switch" | "text" | "number" | "level" | "fixed";

interface Row {
  key: string;
  label: string;
  control: Control;
  hint?: string;
}

/** The settings shown, in order (SRD 04 §4). "fixed" rows need a client.conf edit and a restart. */
const ROWS: Row[] = [
  { key: "tunnel.kill_switch", label: "Kill switch", control: "switch", hint: "Block traffic outside the tunnel" },
  { key: "tunnel.udp_enabled", label: "Fast path (UDP)", control: "switch", hint: "Only while connected" },
  { key: "tunnel.dns_servers", label: "DNS servers", control: "text", hint: "Up to 3, comma separated; empty = server's" },
  { key: "tunnel.udp_silent_drop", label: "Drop bad UDP silently", control: "switch" },
  { key: "tunnel.rekey_interval_s", label: "Rekey interval (s)", control: "number", hint: "60–3600" },
  { key: "logging.level", label: "Log level", control: "level" },
  { key: "logging.file", label: "Log file", control: "text", hint: "Empty = journal" },
  { key: "server.ip", label: "Server", control: "fixed" },
  { key: "server.tcp_port", label: "TCP port", control: "fixed" },
  { key: "server.udp_port", label: "UDP port", control: "fixed" },
];

const LEVELS = ["error", "warn", "info", "debug"];

/**
 * Goal: the Settings tab: read every setting with `vpnctl get` and change it with `vpnctl set`.
 * Receives: running — whether the client runs; settings can be read only then.
 * Returns: the tab.
 * Failure cases: a refused change puts the old value back and shows the client's reason.
 */
export function SettingsTab({ running }: { running: boolean }) {
  const [values, setValues] = useState<Record<string, string>>({});
  const [problem, setProblem] = useState("");

  useEffect(() => {
    if (!running) return;
    Promise.all(ROWS.map(async (row) => [row.key, await api.getSetting(row.key)] as const))
      .then((pairs) => setValues(Object.fromEntries(pairs)))
      .catch((error) => setProblem(errorText(error)));
  }, [running]);

  if (!running) {
    return <p className="muted center">Connect to see and change settings.</p>;
  }

  const change = async (key: string, value: string) => {
    const previous = values[key] ?? "";
    setValues({ ...values, [key]: value });
    setProblem("");
    try {
      await api.setSetting(key, value);
    } catch (error) {
      setValues((current) => ({ ...current, [key]: previous }));
      setProblem(`${key}: ${errorText(error)}`);
    }
  };

  return (
    <section className="settings">
      <h1 className="title">Settings</h1>
      {problem && <p className="problem" role="alert">{problem}</p>}
      {ROWS.map((row) => (
        <SettingRow key={row.key} row={row} value={values[row.key]} onChange={(value) => change(row.key, value)} />
      ))}
      <p className="muted small">Ports, paths and offloads: edit /etc/vpnclient/client.conf, then reconnect.</p>
    </section>
  );
}

/**
 * Goal: one setting with the control that fits it.
 * Receives: row — what to show; value — the current value (undefined while loading);
 *           onChange — called with a new value (text fields: on Enter or leaving the field).
 * Returns: the row.
 * Failure cases: none.
 */
function SettingRow({ row, value, onChange }: { row: Row; value: string | undefined; onChange: (value: string) => void }) {
  const [draft, setDraft] = useState(value ?? "");
  useEffect(() => setDraft(value ?? ""), [value]);
  const id = `setting-${row.key}`;
  const commit = () => draft !== (value ?? "") && onChange(draft);

  let control;
  if (row.control === "switch") {
    control = <input id={id} type="checkbox" className="switch" checked={value === "true"} disabled={value === undefined} onChange={(e) => onChange(String(e.target.checked))} />;
  } else if (row.control === "level") {
    control = (
      <select id={id} value={value ?? ""} disabled={value === undefined} onChange={(e) => onChange(e.target.value)}>
        {LEVELS.map((level) => <option key={level}>{level}</option>)}
      </select>
    );
  } else if (row.control === "fixed") {
    control = <span id={id} className="mono">{value ?? "…"}</span>;
  } else {
    control = (
      <input id={id} type={row.control === "number" ? "number" : "text"} value={draft} disabled={value === undefined}
        onChange={(e) => setDraft(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && commit()} />
    );
  }

  return (
    <div className="row">
      <label htmlFor={id}>
        {row.label}
        <span className="muted small">{row.hint ?? row.key}</span>
      </label>
      {control}
    </div>
  );
}
