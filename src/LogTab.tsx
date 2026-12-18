import { useEffect, useRef, useState } from "react";
import { api, subscribeLog } from "./api";

/** Lines kept on screen, as in the backend. */
const MAX_LINES = 1000;
/** Within this many pixels of the bottom, new lines keep the view scrolled to the end. */
const STICK_TO_BOTTOM_PX = 40;

/**
 * Goal: the Log tab: everything vpn-client printed since the GUI started it, live.
 * Receives: nothing.
 * Returns: the tab.
 * Failure cases: a failed first read shows an empty log; new lines still arrive.
 */
export function LogTab() {
  const [lines, setLines] = useState<string[]>([]);
  const view = useRef<HTMLPreElement>(null);
  const stick = useRef(true);

  useEffect(() => {
    api.logs().then(setLines).catch(() => setLines([]));
    const stop = subscribeLog((line) => setLines((old) => [...old.slice(1 - MAX_LINES), line]));
    return () => {
      stop.then((unlisten) => unlisten()).catch(() => undefined);
    };
  }, []);

  useEffect(() => {
    const element = view.current;
    if (element && stick.current) element.scrollTop = element.scrollHeight;
  }, [lines]);

  const onScroll = () => {
    const element = view.current;
    if (element) stick.current = element.scrollHeight - element.scrollTop - element.clientHeight < STICK_TO_BOTTOM_PX;
  };

  return (
    <section className="page log-page">
      <div className="server-row">
        <h1 className="heading">Log</h1>
        <button className="button small-button" onClick={() => navigator.clipboard.writeText(lines.join("\n"))}
          disabled={lines.length === 0}>Copy</button>
      </div>
      {lines.length === 0
        ? <p className="muted">No output yet. vpn-client's messages appear here once you press Connect.</p>
        : <pre className="log" ref={view} onScroll={onScroll}>{lines.join("\n")}</pre>}
    </section>
  );
}
