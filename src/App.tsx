import { useEffect, useRef, useState } from "react";
import { parseFingerprint, subscribe, type Fingerprint, type Report } from "./api";
import { StatusTab } from "./StatusTab";
import { SettingsTab } from "./SettingsTab";
import { ImportTab } from "./ImportTab";
import { FingerprintPrompt } from "./FingerprintPrompt";

type Tab = "status" | "settings" | "import";

const TABS: { id: Tab; label: string }[] = [
  { id: "status", label: "Status" },
  { id: "settings", label: "Settings" },
  { id: "import", label: "Import" },
];

/**
 * Goal: the whole window: three tabs, plus the fingerprint question on top when one is pending.
 * Receives: nothing.
 * Returns: the app.
 * Failure cases: a failed subscription is logged; the window then shows "Checking…".
 */
export function App() {
  const [tab, setTab] = useState<Tab>("status");
  const [report, setReport] = useState<Report | null>(null);
  const [question, setQuestion] = useState<Fingerprint | null>(null);
  const runningSince = useRef<number | null>(null);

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
          <StatusTab report={report} runningSince={runningSince.current} />
        )}
        {!question && tab === "settings" && <SettingsTab running={!!report?.status} />}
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
            {item.label}
          </button>
        ))}
      </nav>
    </div>
  );
}
