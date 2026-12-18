import { useEffect, useRef, useState } from "react";
import { DEFAULT_CONFIG, isUp, parseFingerprint, parseReconnect, subscribe, type Fingerprint, type Reconnect, type Report, type Startup } from "./api";
import { Icon, type IconName } from "./icons";
import { StatusTab } from "./StatusTab";
import { SettingsTab } from "./SettingsTab";
import { LogTab } from "./LogTab";
import { ImportTab } from "./ImportTab";
import { FingerprintPrompt } from "./FingerprintPrompt";

type Tab = "status" | "settings" | "log" | "import";

/** Where the startup options are remembered between runs of the GUI. */
const DEBUG_LOGGING_KEY = "useless-vpn.debug_logging";
const CONFIG_KEY = "useless-vpn.config";

const TABS: { id: Tab; label: string; icon: IconName }[] = [
  { id: "status", label: "Status", icon: "shield" },
  { id: "settings", label: "Settings", icon: "sliders" },
  { id: "log", label: "Log", icon: "log" },
  { id: "import", label: "Import", icon: "download" },
];

/**
 * Goal: the whole window (mockup A1): four tabs, plus the fingerprint question on top when one is
 * pending.
 * Receives: nothing.
 * Returns: the app.
 * Failure cases: a failed subscription is logged; the window then shows "Checking…".
 */
export function App() {
  const [tab, setTab] = useState<Tab>("status");
  const [report, setReport] = useState<Report | null>(null);
  const [question, setQuestion] = useState<Fingerprint | null>(null);
  const [reconnect, setReconnect] = useState<Reconnect | null>(null);
  const runningSince = useRef<number | null>(null);
  const [startup, setStartup] = useState<Startup>(() => ({
    debugLogging: localStorage.getItem(DEBUG_LOGGING_KEY) === "true",
    config: localStorage.getItem(CONFIG_KEY) || DEFAULT_CONFIG,
  }));

  const changeStartup = (next: Startup) => {
    localStorage.setItem(DEBUG_LOGGING_KEY, String(next.debugLogging));
    localStorage.setItem(CONFIG_KEY, next.config);
    setStartup(next);
  };

  useEffect(() => {
    const stop = subscribe(
      (next) => {
        const state = next.status?.state;
        if (state !== "RUNNING") runningSince.current = null;
        else runningSince.current ??= Date.now();
        if (state !== "CONNECTING") setQuestion(null);
        setReport(next);
      },
      (line) => {
        const asked = parseFingerprint(line);
        if (asked) setQuestion(asked);
        const retry = parseReconnect(line);
        if (retry) setReconnect(retry);
      },
    );
    stop.catch((error) => console.error("can't follow the backend", error));
    return () => {
      stop.then((unlisten) => unlisten()).catch(() => undefined);
    };
  }, []);

  return (
    <div className="app">
      <main className="content">
        {question && <FingerprintPrompt question={question} onDone={() => setQuestion(null)} />}
        {!question && tab === "status" && (
          <StatusTab report={report} runningSince={runningSince.current} reconnect={reconnect} startup={startup}
            onOpenLog={() => setTab("log")} onStartup={changeStartup} />
        )}
        {!question && tab === "settings" && <SettingsTab running={!!report?.status} clientUp={!!report && isUp(report)} startup={startup} onStartup={changeStartup} />}
        {!question && tab === "log" && <LogTab />}
        {!question && tab === "import" && <ImportTab />}
      </main>
      <nav className="tabs">
        {TABS.map((item) => (
          <button
            key={item.id}
            className={item.id === tab ? "tab active" : "tab"}
            aria-current={item.id === tab ? "page" : undefined}
            onClick={() => setTab(item.id)}
          >
            <Icon name={item.icon} />
            {item.label}
          </button>
        ))}
      </nav>
    </div>
  );
}
