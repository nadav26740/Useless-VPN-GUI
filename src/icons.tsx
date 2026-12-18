/** Line icons from mockup A1, drawn on a 24 × 24 grid with the current text colour. */

const PATHS = {
  shield: ["M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6l7-3z"],
  shieldCheck: ["M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6l7-3z", "M8.5 12l2.5 2.5 4.5-5"],
  shieldAlert: ["M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6l7-3z", "M12 8v5", "M12 16v.01"],
  retry: ["M20 11a8 8 0 1 0-2.3 5.7", "M20 5v6h-6"],
  log: ["M4 6h16", "M4 12h16", "M4 18h10"],
  profiles: ["M12 4l8 4-8 4-8-4 8-4z", "M4 12l8 4 8-4", "M4 16l8 4 8-4"],
  check: ["M5 12.5l4.5 4.5L19 7.5"],
  sliders: ["M4 7h10", "M18 7h2", "M4 17h4", "M12 17h8", "M18 7a2 2 0 1 1-4 0 2 2 0 0 1 4 0", "M12 17a2 2 0 1 1-4 0 2 2 0 0 1 4 0"],
  download: ["M12 4v11", "M7 10l5 5 5-5", "M5 20h14"],
  key: ["M12 15a4 4 0 1 1-8 0 4 4 0 0 1 8 0", "M11 12l8-8", "M16 7l2 2", "M14 9l2 2"],
} as const;

export type IconName = keyof typeof PATHS;

/**
 * Goal: draw one icon.
 * Receives: name — which icon; size — width and height in px (default 18).
 * Returns: an SVG hidden from screen readers (the button or text next to it carries the meaning).
 * Failure cases: none.
 */
export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8"
      strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {PATHS[name].map((d) => <path key={d} d={d} />)}
    </svg>
  );
}
