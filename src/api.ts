/**
 * The backend's commands and events (src-tauri/src/commands.rs, monitor.rs), and small pure
 * helpers the screens share.
 */

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface Status {
  state: string;
  transport: string | null;
  tun_ip: string | null;
  tun_ip6: string | null;
  server: string;
  rx_packets: number;
  tx_packets: number;
  dropped: number;
  reconnects: number;
  rx_bytes: number;
  tx_bytes: number;
}

export type VpnctlError =
  | { kind: "refused"; message: string }
  | { kind: "not_running" }
  | { kind: "no_access" }
  | { kind: "broken"; message: string };

export interface Exit {
  /** null when killed by a signal. */
  code: number | null;
  /** The password dialog was dismissed, so the client never started. */
  cancelled: boolean;
  /** Why it stopped, from its last output lines. */
  reason: string | null;
}

export interface Report {
  status: Status | null;
  error: VpnctlError | null;
  /** The vpn-client child this GUI started (src-tauri/src/client.rs). */
  child: { running: boolean; last_exit: Exit | null; other_pid: number | null };
}

/** The `[server]` section of client.conf, as text so the fields can hold what the user types. */
export interface Server {
  ip: string;
  tcp_port: string;
  udp_port: string;
}

/** The client's startup arguments, `vpn-client -c <config> [-v]` (G25). */
export interface Startup {
  debugLogging: boolean;
  config: string;
}

export const DEFAULT_CONFIG = "/etc/vpnclient/client.conf";

export interface Reconnect {
  delayMs: number;
  reason: string;
}

export interface Fingerprint {
  server: string;
  fingerprint: string;
}

/**
 * Goal: turn any rejected command into readable text.
 * Receives: error — what `invoke` rejected with, normally a VpnctlError.
 * Returns: a message for the user.
 * Failure cases: none.
 */
export function errorText(error: unknown): string {
  if (typeof error === "object" && error !== null && "kind" in error) {
    const known = error as VpnctlError;
    switch (known.kind) {
      case "not_running":
        return "The VPN client is not running.";
      case "no_access":
        return "No permission. Add yourself to group vpnusers, then log in again.";
      default:
        return known.message;
    }
  }
  return String(error);
}

/**
 * Goal: read the unknown-server question from a `vpnctl watch` line.
 * Receives: line — one event line, such as `fingerprint 203.0.113.10 SHA256:abc`.
 * Returns: the server and fingerprint, or null for any other line.
 * Failure cases: none; malformed lines give null.
 */
export function parseFingerprint(line: string): Fingerprint | null {
  const [kind, server, fingerprint, extra] = line.trim().split(" ");
  const isQuestion =
    kind === "fingerprint" && !!server && !!fingerprint?.startsWith("SHA256:") && !extra;
  return isQuestion && server && fingerprint ? { server, fingerprint } : null;
}

/**
 * Goal: read a `reconnect <delay_ms> <reason>` line from `vpnctl watch`.
 * Receives: line — one event line.
 * Returns: the delay and reason, or null for any other line.
 * Failure cases: none; malformed lines give null.
 */
export function parseReconnect(line: string): Reconnect | null {
  const match = /^reconnect (\d+) (.+)$/.exec(line.trim());
  return match?.[1] && match[2] ? { delayMs: Number(match[1]), reason: match[2] } : null;
}

/**
 * Goal: say whether Disconnect is the right action (same rule as the backend's Report::is_up).
 * Receives: report — the latest report.
 * Returns: true when the client answers, this GUI's child runs, or another vpn-client runs.
 * Failure cases: none.
 */
export function isUp(report: Report): boolean {
  return !!report.status || report.child.running || report.child.other_pid !== null;
}

/**
 * Goal: say whether the last run failed and nothing runs now (same rule as Report::failed).
 * Receives: report — the latest report.
 * Returns: true when the child exited with an error and no client answers.
 * Failure cases: none.
 */
export function runFailed(report: Report): boolean {
  const exit = report.child.last_exit;
  return !isUp(report) && !!exit && !exit.cancelled && exit.code !== 0;
}

export const api = {
  logs: () => invoke<string[]>("logs"),
  /**
   * server: changed fields to write to client.conf first (one extra password prompt), or null.
   * debugLogging: start the client with -v; config: the -c config file.
   */
  connect: (server: Server | null, debugLogging: boolean, config: string) =>
    invoke<void>("connect", { server, debugLogging, config }),
  readServer: (config: string) => invoke<Server>("read_server", { config }),
  /** The `*.conf` files in /etc/vpnclient, as absolute paths. */
  listProfiles: () => invoke<string[]>("list_profiles"),
  disconnect: () => invoke<void>("disconnect"),
  answerFingerprint: (accept: boolean) => invoke<void>("answer_fingerprint", { accept }),
  getSetting: (key: string) => invoke<string>("get_setting", { key }),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  pickBundle: () => invoke<string | null>("pick_bundle"),
  importBundle: (path: string, force: boolean) =>
    invoke<string>("import_bundle", { path, force }),
};

/**
 * Goal: follow the backend's status reports and event lines.
 * Receives: onReport — called with each report (every 2 s and after changes);
 *           onLine — called with each `vpnctl watch` line.
 * Returns: a function that stops both subscriptions.
 * Failure cases: rejects if Tauri refuses a subscription.
 */
export async function subscribe(
  onReport: (report: Report) => void,
  onLine: (line: string) => void,
): Promise<UnlistenFn> {
  const stopReports = await listen<Report>("status", (event) => onReport(event.payload));
  const stopLines = await listen<string>("vpn_event", (event) => onLine(event.payload));
  return () => {
    stopReports();
    stopLines();
  };
}

/**
 * Goal: follow the client's output lines as it prints them.
 * Receives: onLine — called with each line.
 * Returns: a function that stops the subscription.
 * Failure cases: rejects if Tauri refuses the subscription.
 */
export function subscribeLog(onLine: (line: string) => void): Promise<UnlistenFn> {
  return listen<string>("log_line", (event) => onLine(event.payload));
}
