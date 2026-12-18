import { describe as group, expect, it } from "vitest";
import { errorText, parseFingerprint, refusal, parseReconnect, type Report, type Status } from "./api";
import { describe, explain, formatRate, profileName, rates } from "./StatusTab";
import { grouped } from "./FingerprintPrompt";

const running: Status = {
  state: "RUNNING", transport: "udp", tun_ip: "10.8.0.2/24", tun_ip6: null,
  server: "203.0.113.10", rx_packets: 100, tx_packets: 50, dropped: 0, reconnects: 0,
  rx_bytes: 1000, tx_bytes: 500,
};
const idle = { running: false, last_exit: null, other_pid: null };
const report = (r: Partial<Report>): Report =>
  ({ status: null, error: { kind: "not_running" }, child: idle, up: false, failed: false, ...r });

group("event lines", () => {
  it("reads the fingerprint question", () => {
    expect(parseFingerprint("fingerprint 203.0.113.10 SHA256:abc")).toEqual({ server: "203.0.113.10", fingerprint: "SHA256:abc" });
    for (const line of ["state RUNNING", "fingerprint 1.2.3.4", "fingerprint 1.2.3.4 MD5:x", "fingerprint a SHA256:x y"]) {
      expect(parseFingerprint(line)).toBeNull();
    }
  });
  it("reads reconnect lines", () => {
    expect(parseReconnect("reconnect 8000 tcp connect timeout")).toEqual({ delayMs: 8000, reason: "tcp connect timeout" });
    expect(parseReconnect("state RECONNECTING")).toBeNull();
  });
});

group("circle text (SRD 04 §5)", () => {
  it("covers each state", () => {
    expect(describe(null, null).title).toBe("Checking…");
    expect(describe(report({ status: running, error: null, up: true }), Date.now()).title).toBe("Connected");
    expect(describe(report({ status: { ...running, state: "NETWORK_SETUP" }, error: null, up: true }), null).line)
      .toBe("Setting up the network");
    expect(describe(report({ status: { ...running, state: "NEW_STATE" }, error: null, up: true }), null).line)
      .toBe("new state");
    expect(describe(report({ status: { ...running, state: "RECONNECTING" }, error: null, up: true }), null,
      { delayMs: 8000, reason: "timeout" }).line).toBe("Next try in 8 s · timeout");
    expect(describe(report({ child: { running: true, last_exit: null, other_pid: null } }), null).title).toBe("Connecting…");
    expect(describe(report({ child: { running: true, last_exit: null, other_pid: null }, error: { kind: "no_access" } }), null).line)
      .toContain("vpnusers");
    expect(describe(report({}), null).title).toBe("Disconnected");
    expect(describe(report({ error: { kind: "no_access" } }), null).line).toContain("vpnusers");
  });
  it("shows a failed run, but not a cancelled password dialog", () => {
    const failed = { running: false, last_exit: { code: 1, cancelled: false, reason: "AUTH_FAILED" }, other_pid: null };
    expect(describe(report({ child: failed, failed: true }), null).title).toBe("Failed");
    const cancelled = { running: false, last_exit: { code: 126, cancelled: true, reason: null }, other_pid: null };
    expect(describe(report({ child: cancelled }), null).line).toBe("Connect was cancelled.");
    const clean = { running: false, last_exit: { code: 0, cancelled: false, reason: "user asked" }, other_pid: null };
    expect(describe(report({ child: clean }), null).title).toBe("Disconnected");
  });
  it("shows a client started elsewhere as up", () => {
    const other = report({ error: { kind: "no_access" }, up: true, child: { running: false, last_exit: null, other_pid: 212281 } });
    expect(describe(other, null).line).toContain("process 212281");
    expect(describe(other, null).line).toContain("vpnusers");
  });
  it("gives advice for known failures", () => {
    const exit = (reason: string | null, code: number | null = 1) => ({ code, cancelled: false, reason });
    expect(explain(exit("HOST KEY CHANGED: run ssh-keygen"))).toEqual({
      title: "The server's key changed",
      text: expect.stringContaining("import a new bundle"),
      detail: "HOST KEY CHANGED: run ssh-keygen",
    });
    expect(explain(exit("/etc/vpnclient/client.conf line 1 is not 'key = value'")).title).toBe("Config file problem");
    expect(explain(exit("AUTH_FAILED")).title).toBe("Login refused");
    expect(explain(exit("tls: bad record"))).toEqual({ title: "Stopped with an error", text: "tls: bad record", detail: null });
    expect(explain(exit(null)).text).toBe("The client exited with code 1.");
    expect(explain(exit(null, null)).text).toBe("The client was killed.");
  });
});

group("rates", () => {
  it("computes bits per second and resets on a restart", () => {
    const later = { ...running, rx_bytes: 251_000, tx_bytes: 1_500 };
    expect(rates({ at: 0, status: running }, { at: 2000, status: later })).toEqual([1_000_000, 4_000]);
    expect(rates({ at: 0, status: later }, { at: 1000, status: running })).toBeNull();
    expect(rates(null, { at: 0, status: running })).toBeNull();
  });
  it("picks Gb/s, Mb/s, Kb/s or b/s", () => {
    expect(formatRate(0)).toBe("0 b/s");
    expect(formatRate(850)).toBe("850 b/s");
    expect(formatRate(1_000)).toBe("1.0 Kb/s");
    expect(formatRate(4_200_000)).toBe("4.2 Mb/s");
    expect(formatRate(98_400_000)).toBe("98 Mb/s");
    expect(formatRate(1_250_000_000)).toBe("1.3 Gb/s");
  });
});

group("text helpers", () => {
  it("shows refusals as the client's text", () => {
    expect(errorText({ kind: "refused", message: "invalid out of range" })).toBe("Invalid out of range");
    expect(refusal({ kind: "refused", message: "cancelled" })).toBe("cancelled");
    expect(refusal({ kind: "not_running" })).toBe("");
    expect(refusal("oops")).toBe("");
  });
  it("groups fingerprints by four", () => {
    expect(grouped("SHA256:q83vEkL2u0")).toBe("q83v EkL2 u0");
  });
});

group("profiles", () => {
  it("names a profile by its file", () => {
    expect(profileName("/etc/vpnclient/client.conf")).toBe("client");
    expect(profileName("/etc/vpnclient/work.conf")).toBe("work");
  });
});
