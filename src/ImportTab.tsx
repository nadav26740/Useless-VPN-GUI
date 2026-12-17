import { useState } from "react";
import { api, errorText } from "./api";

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
      setMessage(`${done}. The bundle file holds your private key: delete it now.`);
    } catch (error) {
      const text = errorText(error);
      setNeedsForce(text.includes("use --force"));
      setMessage(text === "cancelled" ? "Import cancelled." : text);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="import">
      <h1 className="title">Import a bundle</h1>
      <p className="muted">Your server admin sends you a .bundle file. Importing it asks for the admin password.</p>
      <button className="primary secondary" onClick={pick} disabled={busy}>Choose bundle file…</button>
      {path && <p className="mono small">{path}</p>}
      {path && !needsForce && (
        <button className="primary" onClick={() => runImport(false)} disabled={busy}>
          {busy ? "Importing…" : "Import"}
        </button>
      )}
      {message && <p className={needsForce ? "problem" : "muted"} role="status">{message}</p>}
      {needsForce && (
        <button className="primary danger" onClick={() => runImport(true)} disabled={busy}>
          Replace the existing setup
        </button>
      )}
    </section>
  );
}
