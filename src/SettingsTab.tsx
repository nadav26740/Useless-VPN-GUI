import { useEffect, useState } from "react";
import { api, errorText, type Startup } from "./api";
import { settings, settingWords } from "./strings";

type Control = "switch" | "text" | "number" | "level" | "fixed";

/** A setting row; its label and hint are in strings.ts under the same key. */
export interface Row {
  key: string;
  control: Control;
}

/** The settings shown, in order (SRD 04 §4). "fixed" rows need a client.conf edit and a restart (G19). */
const ROWS: Row[] = [
  { key: "tunnel.kill_switch", control: "switch" },
  { key: "tunnel.udp_enabled", control: "switch" },
  { key: "tunnel.dns_servers", control: "text" },
  { key: "tunnel.udp_silent_drop", control: "switch" },
  { key: "tunnel.rekey_interval_s", control: "number" },
  { key: "logging.level", control: "level" },
  { key: "logging.file", control: "fixed" },
  { key: "server.ip", control: "fixed" },
  { key: "server.tcp_port", control: "fixed" },
  { key: "server.udp_port", control: "fixed" },
];

/** The two switches the Status tab shows (mockup A1). */
export const QUICK_ROWS = ROWS.slice(0, 2);

const LEVELS = ["error", "warn", "info", "debug"];

/**
 * Goal: read settings with `vpnctl get` while the client runs, and change them with `vpnctl set`.
 * Receives: rows — the settings (a constant array); running — whether the client answers.
 * Returns: the values by key, a change function and the last error text.
 * Failure cases: a refused change puts the old value back and sets the error text.
 */
export function useSettings(rows: Row[], running: boolean) {
  const [values, setValues] = useState<Record<string, string>>({});
  const [problem, setProblem] = useState("");

  useEffect(() => {
    if (!running) return;
    Promise.all(rows.map(async (row) => [row.key, await api.getSetting(row.key)] as const))
      .then((pairs) => setValues(Object.fromEntries(pairs)))
      .catch((error) => setProblem(errorText(error)));
  }, [rows, running]);

  const change = async (key: string, value: string) => {
    const previous = values[key] ?? "";
    setValues((current) => ({ ...current, [key]: value }));
    setProblem("");
    try {
      await api.setSetting(key, value);
    } catch (error) {
      setValues((current) => ({ ...current, [key]: previous }));
      setProblem(settings.refused(key, errorText(error)));
    }
  };

  return { values, change, problem };
}

/** The client's startup argument `-v` (G25); `-c` is the config field. */
const DEBUG_ROW: Row = { key: "startup.debug", control: "switch" };

/**
 * Goal: the Settings tab: the startup options (any time; used at the next Connect), then every
 * live setting of SRD 04 §4 while the client runs.
 * Receives: running — whether the client answers; live settings can be read only then;
 *           startup — the -v and -c options; onStartup — called with changed options;
 *           clientUp — a client runs (or is starting), so the startup options are in use and locked.
 * Returns: the tab.
 * Failure cases: shown as text above the live rows.
 */
export function SettingsTab({ running, clientUp, startup, onStartup }: {
  running: boolean;
  clientUp: boolean;
  startup: Startup;
  onStartup: (startup: Startup) => void;
}) {
  const { values, change, problem } = useSettings(ROWS, running);
  const [config, setConfig] = useState(startup.config);
  useEffect(() => {
    if (clientUp) setConfig(startup.config);
  }, [clientUp, startup.config]);

  const commitConfig = () => {
    if (clientUp) return;
    const path = config.trim();
    if (path && path !== startup.config) onStartup({ ...startup, config: path });
  };

  return (
    <section className="page">
      <h1 className="heading">{settings.heading}</h1>
      <div>
        <h2 className="subheading">{settings.startup}</h2>
        <SettingRow row={DEBUG_ROW} value={String(startup.debugLogging)} locked={clientUp}
          onChange={(value) => onStartup({ ...startup, debugLogging: value === "true" })} />
        <label className="path-field">
          <span>{settings.configFile}<span className="muted small">
            {clientUp ? settings.configLocked : settings.configHow}</span></span>
          <input className="mono" value={config} spellCheck={false} readOnly={clientUp} aria-readonly={clientUp}
            onChange={(e) => setConfig(e.target.value)}
            onBlur={commitConfig} onKeyDown={(e) => e.key === "Enter" && commitConfig()} />
        </label>
        {!clientUp && <p className="muted small">{settings.usedAtConnect}</p>}
      </div>
      <div>
        <h2 className="subheading">{settings.live}</h2>
        {!running && <p className="muted small">{settings.connectFirst}</p>}
        {running && problem && <p className="problem" role="alert">{problem}</p>}
        {running && ROWS.map((row) => (
          <SettingRow key={row.key} row={row} value={values[row.key]} onChange={(value) => change(row.key, value)} />
        ))}
      </div>
      {running && <p className="muted small">{settings.restartOnly(startup.config)}</p>}
    </section>
  );
}

/**
 * Goal: one setting with the control that fits it.
 * Receives: row — what to show; value — the current value (undefined while loading);
 *           onChange — called with a new value (text fields: on Enter or leaving the field);
 *           locked — show the value but don't let it change (a startup option while connected);
 *           its hint then says why.
 * Returns: the row.
 * Failure cases: none.
 */
export function SettingRow({ row, value, onChange, locked = false }: {
  row: Row;
  value: string | undefined;
  onChange: (value: string) => void;
  locked?: boolean;
}) {
  const [draft, setDraft] = useState(value ?? "");
  useEffect(() => setDraft(value ?? ""), [value]);
  const id = `setting-${row.key}`;
  const commit = () => draft !== (value ?? "") && onChange(draft);
  const words = settingWords[row.key];
  const hint = locked ? settings.inUse : words?.hint ?? row.key;

  let control;
  if (row.control === "switch") {
    control = (
      <input id={id} type="checkbox" role="switch" className="switch" checked={value === "true"}
        disabled={locked || value === undefined} onChange={(e) => onChange(String(e.target.checked))} />
    );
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
        {words?.label ?? row.key}
        <span className="muted small">{hint}</span>
      </label>
      {control}
    </div>
  );
}
