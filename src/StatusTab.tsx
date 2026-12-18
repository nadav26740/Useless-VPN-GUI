import { useEffect, useRef, useState } from "react";
import { api, errorText, isUp, runFailed, type Reconnect, type Report, type Server, type Startup, type Status } from "./api";
import { Icon, type IconName } from "./icons";
import { QUICK_ROWS, SettingRow, useSettings } from "./SettingsTab";

type Tone = "off" | "ok" | "busy" | "alert";

interface Look {
  tone: Tone;
  /** Shown inside the circle. */
  title: string;
  line: string;
}

const TONE_ICON: Record<Tone, IconName> = { off: "shield", ok: "shieldCheck", busy: "retry", alert: "shieldAlert" };
/** Until core change CC1 the control socket is root-only, so vpnctl, and with it the fingerprint
 * question, can't reach the client. */
const NO_SOCKET_ACCESS =
  "Can't reach its control socket, so a question about the server's key can't show. Set control_socket_group = vpnusers under [paths] in client.conf and join that group (needs the CC1 client), or for now run: sudo chmod 666 /run/vpnclient/control.sock";

/** Bit-rate samples kept for the sparkline (one per status report, about a minute). */
const HISTORY = 30;

/** Advice for the failure messages the client prints (core `supervisor.cpp`, SRD 04 §5). */
const HINTS: [RegExp, string][] = [
  [/HOST KEY CHANGED/, "The server's key is different from the saved one. Ask your admin, then import a new bundle."],
  [/AUTH_FAILED/, "The server refused this computer's key. Ask your admin for a new bundle."],
  [/REVOKED/, "Your access was revoked. Ask your admin."],
  [/fingerprint rejected/, "You rejected the server's fingerprint."],
  [/client\.conf|\.conf line/, "Fix the config file (Settings › Config file), or import a bundle."],
  [/root|CAP_NET_ADMIN/, "The client must run as root."],
];

/**
 * Goal: pick the words and colour for the current report (SRD 04 §5).
 * Receives: report — the latest report, or null before the first one;
 *           runningSince — when RUNNING was first seen, in ms;
 *           reconnect — the last `reconnect` event, if any.
 * Returns: the tone, the circle text and the line under it.
 * Failure cases: none.
 */
export function describe(report: Report | null, runningSince: number | null, reconnect: Reconnect | null = null): Look {
  if (!report) return { tone: "off", title: "Checking…", line: "" };
  const status = report.status;
  if (status?.state === "RUNNING") {
    const via = status.transport ? `over ${status.transport.toUpperCase()}` : "";
    const since = runningSince ? `for ${minutes(Date.now() - runningSince)}` : "";
    return { tone: "ok", title: "Connected", line: [via, since, status.tun_ip].filter(Boolean).join(" · ") };
  }
  if (status?.state === "RECONNECTING") {
    const next = reconnect ? `Next try in ${Math.ceil(reconnect.delayMs / 1000)} s · ${reconnect.reason}` : "The connection dropped.";
    return { tone: "busy", title: "Reconnecting…", line: next };
  }
  if (status) return { tone: "busy", title: "Connecting…", line: status.state.toLowerCase().replace("_", " ") };
  if (report.child.running && report.error?.kind === "no_access") {
    return { tone: "busy", title: "Connecting…", line: NO_SOCKET_ACCESS };
  }
  if (report.child.running) return { tone: "busy", title: "Connecting…", line: "Starting vpn-client" };
  if (report.child.other_pid !== null) {
    const unreadable = report.error?.kind === "no_access" ? ` ${NO_SOCKET_ACCESS}` : "";
    return { tone: "busy", title: "Connecting…", line: `vpn-client is running (process ${report.child.other_pid}), started outside this window.${unreadable}` };
  }
  if (runFailed(report)) return { tone: "alert", title: "Failed", line: "The last run stopped with an error." };
  if (report.error && report.error.kind !== "not_running") {
    return { tone: "alert", title: "Failed", line: errorText(report.error) };
  }
  const cancelled = report.child.last_exit?.cancelled;
  return { tone: "off", title: "Not connected", line: cancelled ? "Connect was cancelled." : "Your traffic goes out directly." };
}

/**
 * Goal: advice for a failure message.
 * Receives: reason — the client's last message, or null.
 * Returns: one sentence of advice.
 * Failure cases: none; unknown messages point to the log.
 */
export function hintFor(reason: string | null): string {
  return HINTS.find(([pattern]) => reason && pattern.test(reason))?.[1] ?? "Open the log for the details.";
}

/**
 * Goal: short "how long" text.
 * Receives: ms — a duration in milliseconds.
 * Returns: "3 min" or "2 h 5 min".
 * Failure cases: none.
 */
function minutes(ms: number): string {
  const total = Math.floor(ms / 60_000);
  return total < 60 ? `${total} min` : `${Math.floor(total / 60)} h ${total % 60} min`;
}

/**
 * Goal: bits per second from two status reports (REQ-011).
 * Receives: previous and current samples with their times.
 * Returns: [rx, tx] bits per second, or null when there is no earlier sample or a counter went down.
 * Failure cases: none.
 */
export function rates(
  previous: { at: number; status: Status } | null,
  current: { at: number; status: Status },
): [number, number] | null {
  if (!previous || current.at <= previous.at) return null;
  const seconds = (current.at - previous.at) / 1000;
  const rx = current.status.rx_bytes - previous.status.rx_bytes;
  const tx = current.status.tx_bytes - previous.status.tx_bytes;
  return rx < 0 || tx < 0 ? null : [Math.round((rx * 8) / seconds), Math.round((tx * 8) / seconds)];
}

const RATE_UNITS: [number, string][] = [[1e9, "Gb/s"], [1e6, "Mb/s"], [1e3, "Kb/s"]];

/**
 * Goal: a bit rate in the largest unit that fits: Gb/s, Mb/s, Kb/s or b/s (1 K = 1000).
 * Receives: bits — bits per second, 0 or more.
 * Returns: the text, with one decimal below 10 and none from 10 up, such as "4.2 Mb/s" or "850 b/s".
 * Failure cases: none.
 */
export function formatRate(bits: number): string {
  const [size, unit] = RATE_UNITS.find(([size]) => bits >= size) ?? [1, "b/s"];
  const value = bits / size;
  return `${size > 1 && value < 10 ? value.toFixed(1) : Math.round(value)} ${unit}`;
}

/**
 * Goal: the Status tab (mockup A1): server, state circle, main button, failure, traffic, switches.
 * Receives: report — the latest report; runningSince — when RUNNING was first seen;
 *           reconnect — the last reconnect event; startup — the -v and -c options;
 *           onOpenLog — switches to the Log tab; onStartup — called when a profile is picked.
 * Returns: the tab.
 * Failure cases: a refused Connect or Disconnect is shown under the button.
 */
export function StatusTab({ report, runningSince, reconnect, startup, onOpenLog, onStartup }: {
  report: Report | null;
  startup: Startup;
  onStartup: (startup: Startup) => void;
  runningSince: number | null;
  reconnect: Reconnect | null;
  onOpenLog: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const look = describe(report, runningSince, reconnect);
  const status = report?.status ?? null;
  const up = !!report && isUp(report);
  const exit = report?.child.last_exit ?? null;
  const failed = !!report && runFailed(report);
  const [saved, setSaved] = useState<Server | null>(null);
  const [server, setServer] = useState<Server | null>(null);

  useEffect(() => {
    setSaved(null);
    setServer(null);
  }, [startup.config]);

  useEffect(() => {
    if (up) return;
    setProblem("");
    api.readServer(startup.config)
      .then((read) => {
        setSaved(read);
        setServer((typed) => typed ?? read);
      })
      .catch((error) => setProblem(errorText(error)));
  }, [up, startup.config]);

  const changed = !!server && !!saved && JSON.stringify(server) !== JSON.stringify(saved);

  const toggle = async () => {
    setBusy(true);
    setProblem("");
    try {
      if (up) await api.disconnect();
      else {
        await api.connect(changed ? server : null, startup.debugLogging, startup.config);
        if (changed) setSaved(server);
      }
    } catch (error) {
      const text = errorText(error);
      if (text !== "cancelled") setProblem(text);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="page">
      <div className="server-row">
        <div className="field">
          <span className="muted small">{status ? "Server" : "Profile"}</span>
          <span className="mono">{status?.server ?? startup.config}</span>
        </div>
        <ProfileMenu current={startup.config} locked={up} onPick={(config) => onStartup({ ...startup, config })} />
      </div>

      <div className="hero">
        <div className={`ring ${look.tone}`} role="status">
          <Icon name={TONE_ICON[look.tone]} size={40} />
          <span className="ring-text">{look.title}</span>
        </div>
        <p className="muted line">{look.line}</p>
        <button className={up ? "button" : "button go"} onClick={toggle} disabled={busy || !report}>
          {busy ? "Please wait…" : up ? "Disconnect" : "Connect"}
        </button>
        {!up && (
          <span className="muted small">
            Starts vpn-client; asks for the admin password{changed ? " (twice: first to save the server)" : ""}
          </span>
        )}
        {problem && <p className="problem" role="alert">{problem}</p>}
      </div>

      {!up && server && <ServerFields server={server} onChange={setServer} />}

      {failed && exit && (
        <div className="alert-box">
          <strong>Last run stopped: {exit.reason ?? `exit code ${exit.code ?? "none (killed)"}`}</strong>
          <span>{hintFor(exit.reason)}</span>
          <button className="link" onClick={onOpenLog}>Open the log</button>
        </div>
      )}

      {status && <Traffic status={status} />}
      {status && <QuickSwitches />}
    </section>
  );
}

/**
 * Goal: a profile's name for the menu: the file name without `.conf`.
 * Receives: path — an absolute path such as /etc/vpnclient/work.conf.
 * Returns: the name, such as "work".
 * Failure cases: none.
 */
export function profileName(path: string): string {
  return (path.split("/").pop() ?? path).replace(/\.conf$/, "");
}

/**
 * Goal: the button at the top right and its list of profiles, the *.conf files in /etc/vpnclient
 *       (owner, 2026-12-18). Picking one sets the config file (-c) used at the next Connect (G25).
 * Receives: current — the config file in use; locked — a client runs, so the profile can't change;
 *           onPick — called with the chosen path.
 * Returns: the button, and the list below it while open.
 * Failure cases: a folder that can't be listed, or one with no profiles, is said in the list.
 */
function ProfileMenu({ current, locked, onPick }: { current: string; locked: boolean; onPick: (path: string) => void }) {
  const [open, setOpen] = useState(false);
  const [profiles, setProfiles] = useState<string[] | null>(null);
  const [problem, setProblem] = useState("");
  const wrap = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const closeOutside = (event: MouseEvent) => {
      if (!wrap.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", closeOutside);
    return () => document.removeEventListener("mousedown", closeOutside);
  }, [open]);

  const toggle = () => {
    if (open) return setOpen(false);
    setOpen(true);
    setProblem("");
    api.listProfiles().then(setProfiles).catch((error) => setProblem(errorText(error)));
  };
  const pick = (path: string) => {
    setOpen(false);
    if (path !== current) onPick(path);
  };

  return (
    <div className="profile-menu-wrap" ref={wrap}
      onKeyDown={(e) => e.key === "Escape" && setOpen(false)}>
      <button className="icon-button" aria-label="Profiles" aria-haspopup="menu" aria-expanded={open} onClick={toggle}>
        <Icon name="profiles" size={20} />
      </button>
      {open && (
        <div className="profile-menu" role="menu">
          {problem && <p className="problem small">{problem}</p>}
          {!problem && !profiles && <p className="muted small">Loading…</p>}
          {!problem && profiles?.length === 0 && <p className="muted small">No .conf files in /etc/vpnclient</p>}
          {profiles?.map((path) => (
            <button key={path} role="menuitemradio" aria-checked={path === current} disabled={locked}
              className={path === current ? "profile-item current" : "profile-item"} onClick={() => pick(path)}>
              <span>{profileName(path)}</span>
              {path === current && <Icon name="check" size={16} />}
            </button>
          ))}
          {locked && <p className="muted small">In use; disconnect to change the profile</p>}
        </div>
      )}
    </div>
  );
}

/**
 * Goal: the traffic card: bit rates with a sparkline, IPv6, dropped and reconnects.
 * Receives: status — the latest status; a new object per report.
 * Returns: the card.
 * Failure cases: none; the rate shows "…" until two reports arrived.
 */
function Traffic({ status }: { status: Status }) {
  const last = useRef<{ at: number; status: Status } | null>(null);
  const [history, setHistory] = useState<[number, number][]>([]);

  useEffect(() => {
    const sample = { at: Date.now(), status };
    const rate = rates(last.current, sample);
    last.current = sample;
    if (rate) setHistory((old) => [...old.slice(1 - HISTORY), rate]);
  }, [status]);

  const current = history.at(-1);
  return (
    <div className="card">
      <div className="card-head">
        <span>Traffic</span>
        <span className="mono">{current ? `rx ${formatRate(current[0])} · tx ${formatRate(current[1])}` : "…"}</span>
      </div>
      <Sparkline history={history} />
      <dl className="numbers">
        <div><dt>IPv6</dt><dd className="mono">{status.tun_ip6 ?? "none"}</dd></div>
        <div><dt>Dropped</dt><dd>{status.dropped}</dd></div>
        <div><dt>Reconnects</dt><dd>{status.reconnects}</dd></div>
      </dl>
    </div>
  );
}

/**
 * Goal: two lines (received, sent) of the recent bit rates.
 * Receives: history — [rx, tx] samples, oldest first.
 * Returns: an SVG, scaled to the highest value.
 * Failure cases: none; fewer than two samples draw nothing.
 */
function Sparkline({ history }: { history: [number, number][] }) {
  const width = 320;
  const height = 44;
  const top = Math.max(1, ...history.flat());
  const points = (pick: 0 | 1) =>
    history
      .map((sample, i) => `${(i / Math.max(1, history.length - 1)) * width},${height - 2 - (sample[pick] / top) * (height - 4)}`)
      .join(" ");
  return (
    <svg className="sparkline" viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" role="img"
      aria-label="Traffic over the last minute">
      {history.length > 1 && <polyline className="rx" points={points(0)} />}
      {history.length > 1 && <polyline className="tx" points={points(1)} />}
    </svg>
  );
}

/**
 * Goal: the kill switch and UDP switches on the Status tab (mockup A1).
 * Receives: nothing; shown only while the client answers.
 * Returns: the two rows.
 * Failure cases: a refused change shows the client's reason.
 */
function QuickSwitches() {
  const { values, change, problem } = useSettings(QUICK_ROWS, true);
  return (
    <div>
      {QUICK_ROWS.map((row) => (
        <SettingRow key={row.key} row={row} value={values[row.key]} onChange={(value) => change(row.key, value)} />
      ))}
      {problem && <p className="problem" role="alert">{problem}</p>}
    </div>
  );
}

/**
 * Goal: the server address fields shown before Connect (owner, 2026-12-17).
 * Receives: server — the values as typed; onChange — called with the new values on each key.
 * Returns: a card with the IP, TCP port and UDP port fields.
 * Failure cases: none here; the backend checks the values on Connect.
 */
function ServerFields({ server, onChange }: { server: Server; onChange: (server: Server) => void }) {
  const field = (key: keyof Server, label: string, wide = false) => (
    <label className={wide ? "server-field wide" : "server-field"}>
      <span className="muted small">{label}</span>
      <input className="mono" value={server[key]} inputMode={wide ? "decimal" : "numeric"} spellCheck={false}
        onChange={(e) => onChange({ ...server, [key]: e.target.value })} />
    </label>
  );
  return (
    <div className="server-fields">
      {field("ip", "Server IP", true)}
      {field("tcp_port", "TCP port")}
      {field("udp_port", "UDP port")}
    </div>
  );
}
