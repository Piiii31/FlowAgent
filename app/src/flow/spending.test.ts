import { describe, expect, it } from "vitest";
import type { RunRecord } from "../api";
import {
  estimateFor,
  estimateWords,
  meterOf,
  overCap,
  pressureWords,
  soFar,
  spentSince,
  startOfDay,
  startOfMonth,
} from "./spending";

const NOON = new Date(2026, 11, 15, 12, 0, 0);
const secs = (d: Date) => Math.floor(d.getTime() / 1000);

const run = (over: Partial<RunRecord> = {}): RunRecord => ({
  id: "r",
  flow: "Report",
  started: secs(NOON),
  finished: secs(NOON) + 20,
  status: "succeeded",
  trigger: "manual",
  workdir: "",
  inputs: {},
  cost_usd: 0.2,
  input_tokens: 1000,
  output_tokens: 200,
  error: null,
  nodes: [],
  source: null,
  ...over,
});

describe("the start of a day and of a month", () => {
  it("is local midnight, in seconds like the run records", () => {
    expect(startOfDay(NOON)).toBe(secs(new Date(2026, 11, 15)));
    expect(startOfMonth(NOON)).toBe(secs(new Date(2026, 11, 1)));
    expect(startOfMonth(new Date(2027, 0, 31, 23, 59))).toBe(secs(new Date(2027, 0, 1)));
  });
});

describe("what has been spent", () => {
  it("adds up every run since then, including the ones that failed or stopped", () => {
    const runs = [
      run({ cost_usd: 0.3 }),
      run({ cost_usd: 0.2, status: "failed" }),
      run({ cost_usd: 0.1, status: "cancelled" }),
      run({ cost_usd: 9, started: secs(NOON) - 3 * 86_400 }),
    ];
    expect(spentSince(runs, startOfDay(NOON))).toBeCloseTo(0.6);
    expect(spentSince(runs, startOfDay(NOON) - 4 * 86_400)).toBeCloseTo(9.6);
    expect(spentSince([], 0)).toBe(0);
  });
});

describe("a limit for the day or the month", () => {
  const runs = [run({ cost_usd: 4.8 }), run({ cost_usd: 3, started: secs(new Date(2026, 11, 3)) })];

  it("is nothing when none is set", () => {
    expect(overCap(runs, NOON, { dailyLimitUsd: null, monthlyLimitUsd: null })).toBeNull();
  });

  it("is nothing while there is room", () => {
    expect(overCap(runs, NOON, { dailyLimitUsd: 5, monthlyLimitUsd: 20 })).toBeNull();
  });

  it("names the day when it has been reached", () => {
    expect(overCap(runs, NOON, { dailyLimitUsd: 4.8, monthlyLimitUsd: 20 })).toEqual({
      period: "day",
      spent: 4.8,
      cap: 4.8,
    });
  });

  it("names the month when only it has been reached", () => {
    const found = overCap(runs, NOON, { dailyLimitUsd: 50, monthlyLimitUsd: 7 });
    expect(found).toMatchObject({ period: "month", cap: 7 });
    expect(found?.spent).toBeCloseTo(7.8);
  });

  it("says it in words", () => {
    expect(pressureWords({ period: "day", spent: 4.8, cap: 5 })).toBe(
      "You have spent $4.80 today, and your daily limit is $5.00.",
    );
    expect(pressureWords({ period: "month", spent: 20, cap: 20 })).toBe(
      "You have spent $20.00 this month, and your monthly limit is $20.00.",
    );
  });
});

describe("what a flow usually costs", () => {
  it("is known from the runs of that flow that finished", () => {
    const runs = [
      run({ cost_usd: 0.12, input_tokens: 8000, output_tokens: 1000 }),
      run({ cost_usd: 0.3, input_tokens: 15000, output_tokens: 3000 }),
      run({ cost_usd: 0.2, input_tokens: 10000, output_tokens: 2000 }),
      run({ cost_usd: 5, flow: "Another flow" }),
      run({ cost_usd: 7, status: "failed" }),
    ];
    const found = estimateFor(runs, "Report");
    expect(found).toEqual({ runs: 3, low: 0.12, typical: 0.2, high: 0.3, tokens: 12_000 });
  });

  it("looks only at the latest ten", () => {
    // The two oldest are the expensive ones.
    const runs = Array.from({ length: 12 }, (_, n) =>
      run({ cost_usd: n < 2 ? 100 : 0.5, started: secs(NOON) - (12 - n) * 60 }),
    );
    expect(estimateFor(runs, "Report")).toMatchObject({ runs: 10, low: 0.5, high: 0.5 });
  });

  it("knows nothing about a flow that never ran, or ran for nothing", () => {
    expect(estimateFor([], "Report")).toBeNull();
    expect(estimateFor([run({ cost_usd: 0, input_tokens: 0, output_tokens: 0 })], "Report")).toBeNull();
  });

  it("says it as a range with the tokens, or a single figure after one run", () => {
    expect(estimateWords({ runs: 3, low: 0.12, typical: 0.2, high: 0.3, tokens: 12_000 })).toBe(
      "Past runs of this flow cost $0.12 to $0.30 and used about 12k tokens.",
    );
    expect(estimateWords({ runs: 1, low: 0.2, typical: 0.2, high: 0.2, tokens: 900 })).toBe(
      "The last run of this flow cost $0.20 and used about 900 tokens.",
    );
  });
});

describe("an estimate with no tokens counted", () => {
  it("says only what it cost", () => {
    expect(estimateWords({ runs: 1, low: 0.6, typical: 0.6, high: 0.6, tokens: 0 })).toBe(
      "The last run of this flow cost $0.60.",
    );
    expect(estimateWords({ runs: 3, low: 0.5, typical: 0.6, high: 0.7, tokens: 0 })).toBe(
      "Past runs of this flow cost $0.50 to $0.70.",
    );
  });
});

describe("the meter in the run bar", () => {
  it("is nothing when the run has no cap to measure against", () => {
    expect(meterOf({ spent: 0.3, cap: null })).toBeNull();
    expect(meterOf({ spent: 0.3, cap: 0 })).toBeNull();
  });

  it("says what was spent of what may be, and how full it is", () => {
    expect(meterOf({ spent: 0.3, cap: 1 })).toEqual({ words: "$0.30 of $1.00", share: 0.3, level: "ok" });
  });

  it("turns to a warning at four fifths, and to a stop at the whole", () => {
    expect(meterOf({ spent: 0.79, cap: 1 })?.level).toBe("ok");
    expect(meterOf({ spent: 0.8, cap: 1 })?.level).toBe("near");
    expect(meterOf({ spent: 1, cap: 1 })?.level).toBe("over");
  });

  it("never draws more than a full bar", () => {
    expect(meterOf({ spent: 1.6, cap: 1 })?.share).toBe(1);
  });
});

describe("what has been spent so far", () => {
  it("is today's and this month's, from the runs kept", () => {
    const runs = [
      run({ cost_usd: 0.4 }),
      run({ cost_usd: 1.1, started: secs(new Date(2026, 11, 2)) }),
      run({ cost_usd: 9, started: secs(new Date(2026, 10, 30)) }),
    ];
    const found = soFar(runs, NOON);
    expect(found.today).toBeCloseTo(0.4);
    expect(found.month).toBeCloseTo(1.5);
  });
});
