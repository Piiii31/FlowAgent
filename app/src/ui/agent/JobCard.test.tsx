import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test, vi } from "vitest";
import type { FlowJob } from "../../flow/jobs";
import { JobCard } from "./JobCard";

const job = (patch: Partial<FlowJob> = {}): FlowJob => ({
  id: "r1",
  flow: "Research",
  source: "C:/flows/research.md",
  state: "running",
  step: "search: reading page 3",
  costUsd: 0.1234,
  model: null,
  inputs: { topic: "solar power" },
  result: null,
  error: null,
  started: 1,
  ...patch,
});

const draw = (j: FlowJob) => renderToStaticMarkup(<JobCard job={j} onOpen={vi.fn()} onStop={vi.fn()} />);

describe("the card of a flow a model started", () => {
  test("shows what it is doing, what it was given and a way to stop it", () => {
    const html = draw(job());
    expect(html).toContain("Research");
    expect(html).toContain("Running");
    expect(html).toContain("reading page 3");
    expect(html).toContain("topic: solar power");
    expect(html).toContain("Stop");
    expect(html).toContain("Open the flow");
  });

  test("has no stop once it is over, and says how it went", () => {
    const html = draw(job({ state: "failed", error: "search: out of credit", step: null }));
    expect(html).not.toContain("Stop");
    expect(html).toContain("Failed");
    expect(html).toContain("out of credit");
  });

  test("says which model every step was put on", () => {
    expect(draw(job({ model: "openrouter:free-model" }))).toContain("every step on openrouter:free-model");
  });

  test("offers no opening of a flow that has no file", () => {
    expect(draw(job({ source: null }))).not.toContain("Open the flow");
  });

  test("a flow's own text is shown as text, never as markup", () => {
    const html = draw(job({ flow: "<img src=x onerror=alert(1)>" }));
    expect(html).not.toContain("<img");
  });
});
