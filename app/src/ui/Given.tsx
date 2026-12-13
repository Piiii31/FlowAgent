/** What a step was asked, as plain text: it is what was sent, marks and all. */
export function Given({ text }: { text: string }) {
  return (
    <details className="given">
      <summary>What it was given</summary>
      <div className="selectable" tabIndex={0} role="region" aria-label="What it was given">
        {text}
      </div>
    </details>
  );
}
