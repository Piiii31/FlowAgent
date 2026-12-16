import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { Forecast } from "./Forecast";

const estimate = { runs: 3, low: 0.12, typical: 0.2, high: 0.3, tokens: 12_000 };
const pressure = { period: "day" as const, spent: 4.8, cap: 5 };
const shown = (props: Partial<Parameters<typeof Forecast>[0]> = {}) =>
  renderToStaticMarkup(
    <Forecast estimate={null} pressure={null} agreed={false} onAgree={() => {}} {...props} />,
  );

describe("what a run is expected to cost", () => {
  test("says nothing for a flow that never ran", () => {
    expect(shown()).toBe("");
  });

  test("says what past runs cost, in dollars and tokens", () => {
    const html = shown({ estimate });
    expect(html).toContain("Past runs of this flow cost $0.12 to $0.30 and used about 12k tokens.");
  });

  test("asks before a run when the day's limit has been reached", () => {
    const html = shown({ pressure });
    expect(html).toContain("You have spent $4.80 today, and your daily limit is $5.00.");
    expect(html).toContain("Run it anyway");
    expect(html).not.toContain("checked");
  });

  test("shows the yes once it is given", () => {
    expect(shown({ pressure, agreed: true })).toContain("checked");
  });
});
