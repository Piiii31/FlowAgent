import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, test } from "vitest";
import { currentNotice, hideNotice, noticeLife, showNotice, subscribeNotice } from "./notices";
import { NoticeView } from "./Notice";

afterEach(() => {
  const now = currentNotice();
  if (now) hideNotice(now.id);
});

describe("the notice that slides in from the top", () => {
  test("shows one message, and a newer one replaces it", () => {
    const first = showNotice({ kind: "done", title: "A finished", text: "ok" });
    expect(currentNotice()?.title).toBe("A finished");
    const second = showNotice({ kind: "failed", title: "B failed", text: "no" });
    expect(second).not.toBe(first);
    expect(currentNotice()?.title).toBe("B failed");
  });

  test("closing an old one does not close the newer one", () => {
    const first = showNotice({ kind: "info", title: "old", text: "" });
    showNotice({ kind: "info", title: "new", text: "" });
    hideNotice(first);
    expect(currentNotice()?.title).toBe("new");
  });

  test("tells whoever is listening", () => {
    let heard = 0;
    const stop = subscribeNotice(() => heard++);
    const id = showNotice({ kind: "info", title: "x", text: "" });
    hideNotice(id);
    stop();
    showNotice({ kind: "info", title: "y", text: "" });
    expect(heard).toBe(2);
  });

  test("stays longer when something went wrong", () => {
    expect(noticeLife("failed")).toBeGreaterThan(noticeLife("done"));
    expect(noticeLife("done")).toBeGreaterThanOrEqual(5000);
  });
});

describe("what it looks like", () => {
  const shown = (extra = {}) =>
    renderToStaticMarkup(
      <NoticeView
        notice={{ id: 1, kind: "done", title: "Weekly update finished", text: "It cost $0.12.", ...extra }}
        leaving={false}
        onClose={() => {}}
      />,
    );

  test("names what happened, says more, and can be closed", () => {
    const html = shown();
    expect(html).toContain("Weekly update finished");
    expect(html).toContain("It cost $0.12.");
    expect(html).toContain('aria-label="Close"');
    expect(html).toContain('data-kind="done"');
  });

  test("offers an action when there is one", () => {
    expect(shown({ action: { label: "Read the answer", run: () => {} } })).toContain("Read the answer");
    expect(shown()).not.toContain("Read the answer");
  });

  test("is announced politely and does not take the keys", () => {
    const html = shown();
    expect(html).toContain('role="status"');
    expect(html).not.toContain("autofocus");
    expect(html).not.toContain('role="alert"');
  });

  test("shows no HTML that came inside the text", () => {
    const html = shown({ title: "<img src=x onerror=alert(1)>", text: "<b>x</b>" });
    expect(html).not.toContain("<img");
    expect(html).not.toContain("<b>");
  });
});
