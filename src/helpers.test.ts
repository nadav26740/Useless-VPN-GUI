import { describe as group, expect, it } from "vitest";
import { errorText, parseFingerprint, type Report, type Status } from "./api";
import { describe, rates } from "./StatusTab";

const running: Status = {
  state: "RUNNING", transport: "udp", tun_ip: "10.8.0.2/24", tun_ip6: null,
  server: "203.0.113.10", rx_packets: 100, tx_packets: 50, dropped: 0, reconnects: 0,
};

group("parseFingerprint", () => {
  it("reads the question", () => {
    expect(parseFingerprint("fingerprint 203.0.113.10 SHA256:abc")).toEqual({ server: "203.0.113.10", fingerprint: "SHA256:abc" });
  });
  it("ignores other lines", () => {
    for (const line of ["state RUNNING", "fingerprint 1.2.3.4", "fingerprint 1.2.3.4 MD5:x", "fingerprint a SHA256:x y"]) {
      expect(parseFingerprint(line)).toBeNull();
    }
  });
});

group("describe (SRD 04 §5)", () => {
  const report = (r: Partial<Report>): Report => ({ status: null, error: null, unit_failed: false, ...r });
  it("covers each state", () => {
    expect(describe(null, null).title).toBe("Checking…");
    expect(describe(report({ status: running }), Date.now()).title).toBe("Connected");
    expect(describe(report({ status: { ...running, state: "RECONNECTING" } }), null).tone).toBe("busy");
    expect(describe(report({ error: { kind: "not_running" } }), null).title).toBe("Not connected");
    expect(describe(report({ error: { kind: "not_running" }, unit_failed: true }), null).tone).toBe("alert");
    expect(describe(report({ error: { kind: "no_access" } }), null).line).toContain("vpnusers");
  });
});

group("rates", () => {
  it("computes packets per second and resets on a restart", () => {
    const later = { ...running, rx_packets: 1124, tx_packets: 1074 };
    expect(rates({ at: 0, status: running }, { at: 2000, status: later })).toEqual([512, 512]);
    expect(rates({ at: 0, status: later }, { at: 1000, status: running })).toBeNull();
    expect(rates(null, { at: 0, status: running })).toBeNull();
  });
});

group("errorText", () => {
  it("shows refusals as the client's text", () => {
    expect(errorText({ kind: "refused", message: "invalid out of range" })).toBe("invalid out of range");
  });
});
