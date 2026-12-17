import { useState } from "react";
import { api, errorText, type Fingerprint } from "./api";

/**
 * Goal: ask the user to check an unknown server's fingerprint (SRD US-004). Nothing is accepted
 * without the user's click (REQ-021).
 * Receives: question — the server and fingerprint; onDone — called once answered or gone.
 * Returns: the prompt.
 * Failure cases: a question that is already gone (no_pending_fingerprint) just closes the prompt;
 * other errors are shown.
 */
export function FingerprintPrompt({ question, onDone }: { question: Fingerprint; onDone: () => void }) {
  const [problem, setProblem] = useState("");

  const answer = async (accept: boolean) => {
    try {
      await api.answerFingerprint(accept);
      onDone();
    } catch (error) {
      const text = errorText(error);
      if (text.startsWith("no_pending_fingerprint")) onDone();
      else setProblem(text);
    }
  };

  return (
    <section className="fingerprint">
      <h1 className="title">Check this server</h1>
      <p>
        This computer has not seen <span className="mono">{question.server}</span> before. Compare the
        fingerprint with the one your admin sent you.
      </p>
      <p className="card mono fp">{question.fingerprint}</p>
      <p className="muted small">Accept only if every character matches.</p>
      {problem && <p className="problem" role="alert">{problem}</p>}
      <div className="pair">
        <button className="primary secondary" onClick={() => answer(false)}>Reject</button>
        <button className="primary accent" onClick={() => answer(true)}>They match</button>
      </div>
    </section>
  );
}
