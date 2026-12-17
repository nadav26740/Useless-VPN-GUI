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
}

export type VpnctlError =
  | { kind: "refused"; message: string }
  | { kind: "not_running" }
  | { kind: "no_access" }
  | { kind: "broken"; message: string };

export interface Report {
  status: Status | null;
  error: VpnctlError | null;
  unit_failed: boolean;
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

export const api = {
  connect: () => invoke<void>("connect"),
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
