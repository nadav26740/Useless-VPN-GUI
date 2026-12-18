/**
 * Every word the window shows (SRD 04 §7). Screens import from here; nothing else holds UI text.
 * The tray's words are in src-tauri/src/tray.rs.
 */

export const tabs = { status: "Status", settings: "Settings", log: "Log", import: "Import" };

const STAGES: Record<string, string> = {
  STARTING: "Starting the client",
  STARTUP: "Starting the client",
  CONNECTING: "Logging in",
  NETWORK_SETUP: "Setting up the network",
  TERMINATING: "Stopping the client",
};

/** The circle and the line under it (SRD 04 §5, 03 §4). */
export const circle = {
  checking: "Checking…",
  connected: "Connected",
  connecting: "Connecting…",
  reconnecting: "Reconnecting…",
  failed: "Failed",
  disconnected: "Disconnected",
  over: (transport: string) => `over ${transport.toUpperCase()}`,
  forTime: (time: string) => `for ${time}`,
  nextTry: (seconds: number, reason: string) => `Next try in ${seconds} s · ${reason}`,
  dropped: "The connection dropped.",
  /** The line while connecting, by the client's state; other states show in lower case. */
  stage: (state: string) => STAGES[state] ?? state.toLowerCase().replaceAll("_", " "),
  starting: "Starting the client",
  elsewhere: (pid: number) => `vpn-client is running (process ${pid}), started outside this window.`,
  lastRunFailed: "The last run stopped with an error.",
  cancelled: "Connect was cancelled.",
  direct: "Your traffic goes out directly.",
  noSocketAccess:
    "This window can't reach the client, so it can't show the server's key question. Join group vpnusers, then log out and back in.",
};

/** "3 min" or "2 h 5 min". */
export const duration = (hours: number, minutes: number) => (hours ? `${hours} h ${minutes} min` : `${minutes} min`);

/** Title and advice for the failure messages the client prints (core `supervisor.cpp`, SRD 04 §5). */
export const failures: { pattern: RegExp; title: string; text: string }[] = [
  {
    pattern: /HOST KEY CHANGED/,
    title: "The server's key changed",
    text: "The server's key is different from the saved one. This can mean an attack. Ask your admin; if the key really changed, import a new bundle.",
  },
  {
    pattern: /AUTH_FAILED/,
    title: "Login refused",
    text: "The server doesn't know your key. Ask your admin to add you, or import a new bundle.",
  },
  { pattern: /REVOKED/, title: "Access removed", text: "The admin removed your access. Ask your admin if this is a mistake." },
  {
    pattern: /fingerprint rejected/,
    title: "Server rejected",
    text: "You rejected the server's fingerprint. Press Connect to see it again.",
  },
  {
    pattern: /client\.conf|\.conf line/,
    title: "Config file problem",
    text: "Fix the config file (Settings › Config file), or import a bundle.",
  },
  {
    pattern: /root|CAP_NET_ADMIN/,
    title: "Missing permissions",
    text: "The client needs root. Press Connect again and enter the admin password.",
  },
];
/** Any other failure: this title, and the client's last line as the text. */
export const otherFailure = {
  title: "Stopped with an error",
  exit: (code: number | null) => (code === null ? "The client was killed." : `The client exited with code ${code}.`),
};

export const status = {
  server: "Server",
  profile: "Profile",
  wait: "Please wait…",
  connect: "Connect",
  disconnect: "Disconnect",
  connectNote: (twice: boolean) =>
    `Starts vpn-client; asks for the admin password${twice ? " (twice: first to save the server)" : ""}`,
  openLog: "Open the log",
  serverIp: "Server IP",
  tcpPort: "TCP port",
  udpPort: "UDP port",
};

export const profiles = {
  button: "Profiles",
  loading: "Loading…",
  none: "No .conf files in /etc/vpnclient",
  locked: "In use; disconnect to change the profile",
};

export const traffic = {
  title: "Traffic",
  rates: (rx: string, tx: string) => `rx ${rx} · tx ${tx}`,
  waiting: "…",
  ipv6: "IPv6",
  none: "none",
  dropped: "Dropped",
  reconnects: "Reconnects",
  chart: "Traffic over the last minute",
};

/** Label and the small text under it, by config key (SRD 04 §4). Without a hint the key shows. */
export const settingWords: Record<string, { label: string; hint?: string }> = {
  "tunnel.kill_switch": { label: "Kill switch", hint: "Block traffic outside the tunnel" },
  "tunnel.udp_enabled": { label: "Fast path (UDP)", hint: "Falls back to TCP on its own" },
  "tunnel.dns_servers": { label: "DNS servers", hint: "Up to 3, comma separated; empty = server's" },
  "tunnel.udp_silent_drop": { label: "Drop bad UDP silently" },
  "tunnel.rekey_interval_s": { label: "Rekey interval (s)", hint: "60–3600" },
  "logging.level": { label: "Log level" },
  "logging.file": { label: "Log file", hint: "Empty = the Log tab" },
  "server.ip": { label: "Server" },
  "server.tcp_port": { label: "TCP port" },
  "server.udp_port": { label: "UDP port" },
  "startup.debug": { label: "Debug logging (-v)", hint: "More detail in the Log tab" },
};

export const settings = {
  heading: "Settings",
  startup: "Startup options",
  inUse: "In use; disconnect to change it",
  configFile: "Config file (-c)",
  configLocked: " · In use; disconnect to change it",
  configHow: " · Enter or leave the field to use it",
  usedAtConnect: "Used when you press Connect.",
  live: "While connected",
  connectFirst: "Connect to see and change these settings.",
  restartOnly: (config: string) => `Log file, ports, paths and offloads: edit ${config}, then reconnect.`,
  refused: (key: string, reason: string) => `${key}: ${reason}`,
};

export const log = {
  heading: "Log",
  copy: "Copy",
  empty: "No output yet. vpn-client's messages appear here once you press Connect.",
};

export const bundle = {
  heading: "Import a bundle",
  intro: "Your server admin sends you a .bundle file. Importing it asks for the admin password.",
  choose: "Choose bundle file…",
  import: "Import",
  importing: "Importing…",
  done: (message: string) => `${message}. The bundle file holds your private key: delete it now.`,
  cancelled: "Import cancelled.",
  replace: "Replace the existing setup",
};

export const fingerprint = {
  heading: "Check this server",
  unseenBefore: "This computer has not seen",
  unseenAfter: "before. Compare the fingerprint with the one your admin sent you.",
  label: "ED25519 fingerprint",
  grouped: "Grouped:",
  advice: "Accept only if every character matches. If the key ever changes, the client refuses to connect.",
  reject: "Reject",
  accept: "They match",
};

export const errors = {
  notRunning: "The VPN client is not running.",
  noAccess: "No access to the client. Join group vpnusers, then log out and back in.",
};
