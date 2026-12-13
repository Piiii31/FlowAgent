/** Two leaning strokes: the mark of FlowAgent. */
export function Logo({ width = 36 }: { width?: number }) {
  return (
    <svg width={width} height={(width * 26) / 36} viewBox="0 0 36 26" aria-hidden="true">
      <path d="M6 20 15 6" stroke="var(--brand-lime)" strokeWidth="9" strokeLinecap="round" />
      <path d="M21 20 30 6" stroke="var(--brand-rose)" strokeWidth="9" strokeLinecap="round" />
    </svg>
  );
}
