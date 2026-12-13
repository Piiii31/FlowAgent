/** Small drawings for the help. They use the theme's colours, and carry no
 *  meaning the words beside them do not. */
function Art({ children, width = 160 }: { children: React.ReactNode; width?: number }) {
  return (
    <svg className="help-art" viewBox={`0 0 ${width} 80`} aria-hidden="true">
      {children}
    </svg>
  );
}

const card = { fill: "var(--surface)", stroke: "var(--border-strong)", strokeWidth: 1.5 };
const line = { stroke: "var(--border-strong)", strokeWidth: 3, strokeLinecap: "round" as const };
const lime = { fill: "var(--brand-lime)" };
const rose = { fill: "var(--brand-rose)" };

/** Three jobs joined in a line, the last one split off in two. */
export function FlowArt() {
  return (
    <Art width={260}>
      <path d="M62 40H96M158 40C176 40 172 18 192 18M158 40C176 40 172 62 192 62" fill="none" {...line} />
      {[
        [8, 26, rose],
        [96, 26, lime],
        [192, 4, rose],
        [192, 48, lime],
      ].map(([x, y, dot]) => (
        <g key={`${x}-${y}`} transform={`translate(${x} ${y})`}>
          <rect width="60" height="28" rx="9" {...card} />
          <circle cx="14" cy="14" r="6" {...(dot as typeof lime)} />
          <path d="M28 11H48M28 18H42" {...line} />
        </g>
      ))}
    </Art>
  );
}

/** A sentence being typed. */
export function SayArt() {
  return (
    <Art>
      <rect x="14" y="18" width="132" height="44" rx="12" {...card} />
      <path d="M28 34H94M28 46H72" {...line} />
      <circle cx="124" cy="40" r="12" {...lime} />
      <path d="M124 46V35M119 39l5-5 5 5" fill="none" stroke="var(--on-lime)" strokeWidth="2.5" />
    </Art>
  );
}

/** Steps to look over. */
export function CheckArt() {
  return (
    <Art>
      <path d="M58 40H102" {...line} />
      {[10, 102].map((x) => (
        <g key={x} transform={`translate(${x} 22)`}>
          <rect width="48" height="36" rx="10" {...card} />
          <path d="M12 14H36M12 23H28" {...line} />
        </g>
      ))}
      <circle cx="80" cy="40" r="10" {...rose} />
      <path d="M80 35V45M75 40H85" stroke="var(--surface)" strokeWidth="2.5" />
    </Art>
  );
}

/** The run button, and what comes of it. */
export function RunArt() {
  return (
    <Art>
      <circle cx="46" cy="40" r="24" {...lime} />
      <path d="M40 29L58 40L40 51Z" fill="var(--on-lime)" />
      <rect x="86" y="16" width="62" height="48" rx="10" {...card} />
      <path d="M98 30H136M98 40H128M98 50H134" {...line} />
    </Art>
  );
}
