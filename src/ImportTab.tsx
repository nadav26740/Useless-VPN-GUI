import { useState } from "react";
import { api, errorText, refusal } from "./api";
import { bundle } from "./strings";

/**
 * Goal: the Import tab: pick a bundle and install it with `pkexec vpnctl import` (SRD US-007).
 * Receives: nothing.
 * Returns: the tab.
 * Failure cases: a cancelled password dialog, an existing setup (offers to replace it) and any
 * other refusal are shown as text.
 */
export function ImportTab() {
  const [path, setPath] = useState<string | null>(null);
  const [message, setMessage] = useState("");
  const [needsForce, setNeedsForce] = useState(false);
  const [busy, setBusy] = useState(false);

  const pick = async () => {
    setMessage("");
    setNeedsForce(false);
    setPath(await api.pickBundle());
  };

  const runImport = async (force: boolean) => {
    if (!path) return;
    setBusy(true);
    setNeedsForce(false);
    try {
      const done = await api.importBundle(path, force);
      setMessage(bundle.done(done));
    } catch (error) {
      const reason = refusal(error);
      setNeedsForce(reason.includes("use --force"));
      setMessage(reason === "cancelled" ? bundle.cancelled : errorText(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="page">
      <h1 className="heading">{bundle.heading}</h1>
      <p className="muted">{bundle.intro}</p>
      <button className="button" onClick={pick} disabled={busy}>{bundle.choose}</button>
      {path && <p className="mono small">{path}</p>}
      {path && !needsForce && (
        <button className="button go" onClick={() => runImport(false)} disabled={busy}>
          {busy ? bundle.importing : bundle.import}
        </button>
      )}
      {message && <p className={needsForce ? "problem" : "muted"} role="status">{message}</p>}
      {needsForce && (
        <button className="button danger" onClick={() => runImport(true)} disabled={busy}>
          {bundle.replace}
        </button>
      )}
    </section>
  );
}
