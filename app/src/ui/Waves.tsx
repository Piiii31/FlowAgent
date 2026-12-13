import { useId } from "react";

/** Soft rose and lime shapes for the bottom corner of a panel. Decoration only.
 *  `bold` is for a corner that no words pass over. */
export function Waves({ bold }: { bold?: boolean }) {
  // Each drawing names its own colours: one that is hidden cannot blank another.
  const id = useId();
  const rose = `${id}rose`;
  const lime = `${id}lime`;
  return (
    <svg
      className="waves"
      data-bold={bold || undefined}
      viewBox="0 0 260 144"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={rose} x1="0" y1="1" x2="1" y2="0">
          <stop offset="0" stopColor="var(--brand-rose)" stopOpacity="0" />
          <stop offset="1" stopColor="var(--brand-rose)" stopOpacity={bold ? 1 : 0.55} />
        </linearGradient>
        <linearGradient id={lime} x1="0" y1="1" x2="1" y2="0">
          <stop offset="0" stopColor="var(--brand-lime)" stopOpacity="0" />
          <stop offset="1" stopColor="var(--brand-lime)" stopOpacity={bold ? 0.8 : 0.4} />
        </linearGradient>
      </defs>
      <path d="M0 144 C70 132 90 86 160 92 C210 96 236 62 260 40 L260 144 Z" fill={`url(#${lime})`} />
      <path d="M40 144 C110 140 120 104 180 112 C222 118 240 96 260 78 L260 144 Z" fill={`url(#${rose})`} />
      {bold && (
        <path d="M90 144 C140 146 160 118 200 126 C232 132 246 116 260 106 L260 144 Z" fill={`url(#${rose})`} />
      )}
    </svg>
  );
}
