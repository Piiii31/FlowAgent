import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { YourApps } from "./YourApps";

const used = [
  { connector: "crm", app: "crm-1", steps: ["read", "write"], changing: ["write"] },
];

describe("a flow from outside that uses one of your apps", () => {
  it("says which app, and what each step does with it", () => {
    const html = renderToStaticMarkup(
      <YourApps used={used} mine={[{ id: "crm-1", name: "My CRM", hasData: true }]} />,
    );
    expect(html).toContain("My CRM");
    expect(html).toContain("read reads its data");
    expect(html).toContain("write reads and may change its data");
    expect(html).toContain("asks before it touches your data");
  });

  it("says when you do not have the app", () => {
    const html = renderToStaticMarkup(<YourApps used={used} mine={[]} />);
    expect(html).toContain("crm is not on this computer");
    expect(html).toContain("ask for the app file");
    expect(html).not.toContain("asks before it touches your data");
  });

  it("claims nothing about an app before your apps are known", () => {
    const html = renderToStaticMarkup(<YourApps used={used} mine={null} />);
    expect(html).not.toContain("not on this computer");
  });
});
