import { useEffect, useRef, useState } from "react";
import { api, errorText, type Report, type Status } from "./api";

interface Look {
  tone: "off" | "ok" | "busy" | "alert";
  title: string;
  line: string;
}

/**
 * Goal: pick the words and colour for the current report (SRD 04 §5).
 * Receives: report — the latest report, or null before the first one;
 *           runningSince — when RUNNING was first seen, in ms.
 * Returns: the tone, title and line to show.
 * Failure cases: none.
 */
export function describe(report: Report | null, runningSince: number | null): Look {
  if (!report) return { tone: "off", title: "Checking…", line: "" };
  const status = report.status;
  if (status?.state === "RUNNING") {
    const via = status.transport ? `over ${status.transport.toUpperCase()}` : "";
    const since = runningSince ? `for ${minutes(Date.now() - runningSince)}` : "";
    return { tone: "ok", title: "Connected", line: [via, since, status.tun_ip].filter(Boolean).join(" · ") };
  }
  if (status?.state === "RECONNECTING") {
    return { tone: "busy", title: "Reconnecting", line: "The connection dropped. Trying again…" };
  }
  if (status) return { tone: "busy", title: "Connecting", line: status.state.toLowerCase().replace("_", " ") };
  if (report.unit_failed) {
    return { tone: "alert", title: "Stopped with an error", line: "See: journalctl -u vpn-client" };
  }
  if (report.error && report.error.kind !== "not_running") {
    return { tone: "alert", title: "Can't reach the client", line: errorText(report.error) };
  }
  return { tone: "off", title: "Not connected", line: "Your traffic goes out directly." };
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
 * Goal: packets per second from two status reports.
 * Receives: previous and current samples with their times.
 * Returns: [rx, tx] per second, or null when there is no earlier sample or a counter went down.
 * Failure cases: none.
 */
export function rates(
  previous: { at: number; status: Status } | null,
  current: { at: number; status: Status },
): [number, number] | null {
  if (!previous || current.at <= previous.at) return null;
  const seconds = (current.at - previous.at) / 1000;
  const rx = current.status.rx_packets - previous.status.rx_packets;
  const tx = current.status.tx_packets - previous.status.tx_packets;
  return rx < 0 || tx < 0 ? null : [Math.round(rx / seconds), Math.round(tx / seconds)];
}

/**
 * Goal: the Status tab (mockup A1): state, main button and the tunnel's numbers.
 * Receives: report — the latest report; runningSince — when RUNNING was first seen.
 * Returns: the tab.
 * Failure cases: a refused Connect or Disconnect is shown under the button.
 */
export function StatusTab({ report, runningSince }: { report: Report | null; runningSince: number | null }) {
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const lastSample = useRef<{ at: number; status: Status } | null>(null);
  const look = describe(report, runningSince);
  const status = report?.status ?? null;

  const [perSecond, setPerSecond] = useState<[number, number] | null>(null);

  useEffect(() => {
    if (!status) {
      lastSample.current = null;
      setPerSecond(null);
      return;
    }
    const sample = { at: Date.now(), status };
    setPerSecond(rates(lastSample.current, sample));
    lastSample.current = sample;
  }, [status]);

  const toggle = async () => {
    setBusy(true);
    setProblem("");
    try {
      await (status ? api.disconnect() : api.connect());
    } catch (error) {
      setProblem(errorText(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="status">
      <p className="muted">Server <span className="mono">{status?.server ?? "—"}</span></p>
      <div className={`ring ${look.tone}`} aria-hidden="true" />
      <h1 className={`title ${look.tone}`}>{look.title}</h1>
      <p className="muted line">{look.line}</p>
      <button className={status ? "primary secondary" : "primary"} onClick={toggle} disabled={busy || !report}>
        {busy ? "Please wait…" : status ? "Disconnect" : "Connect"}
      </button>
      {problem && <p className="problem" role="alert">{problem}</p>}
      {status && (
        <dl className="card numbers">
          <div><dt>Packets in / out</dt><dd>{perSecond ? `${perSecond[0]} / ${perSecond[1]} per s` : "…"}</dd></div>
          <div><dt>IPv6</dt><dd className="mono">{status.tun_ip6 ?? "none"}</dd></div>
          <div><dt>Dropped</dt><dd>{status.dropped}</dd></div>
          <div><dt>Reconnects</dt><dd>{status.reconnects}</dd></div>
        </dl>
      )}
    </section>
  );
}
