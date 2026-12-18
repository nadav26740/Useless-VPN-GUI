import { useState } from "react";
import { api, errorText, refusal, type Fingerprint } from "./api";
import { Icon } from "./icons";
import { fingerprint as words } from "./strings";

/** Characters per group when the fingerprint is shown grouped, for comparing by eye. */
const GROUP = 4;

/**
 * Goal: split a fingerprint into short groups that are easier to compare.
 * Receives: fingerprint — such as `SHA256:q83vEkL2…`.
 * Returns: the part after `SHA256:` in groups of four, separated by spaces.
 * Failure cases: none.
 */
export function grouped(fingerprint: string): string {
  const body = fingerprint.replace(/^SHA256:/, "");
  return body.match(new RegExp(`.{1,${GROUP}}`, "g"))?.join(" ") ?? "";
}

/**
 * Goal: ask the user to check an unknown server's fingerprint (SRD US-004, mockup A-States).
 * Nothing is accepted without the user's click (REQ-021).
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
      if (refusal(error).startsWith("no_pending_fingerprint")) onDone();
      else setProblem(errorText(error));
    }
  };

  return (
    <section className="page fingerprint">
      <div className="title-row">
        <span className="accent-text"><Icon name="key" size={28} /></span>
        <h1 className="heading">{words.heading}</h1>
      </div>
      <p>
        {words.unseenBefore} <span className="mono">{question.server}</span> {words.unseenAfter}
      </p>
      <div className="card">
        <span className="muted small">{words.label}</span>
        <span className="mono fp">{question.fingerprint}</span>
        <span className="muted small mono">{words.grouped} {grouped(question.fingerprint)}</span>
      </div>
      <p className="muted">{words.advice}</p>
      {problem && <p className="problem" role="alert">{problem}</p>}
      <div className="pair">
        <button className="button" onClick={() => answer(false)}>{words.reject}</button>
        <button className="button accent" onClick={() => answer(true)}>{words.accept}</button>
      </div>
    </section>
  );
}
