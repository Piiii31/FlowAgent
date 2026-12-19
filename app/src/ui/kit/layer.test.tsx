import type { ReactElement, ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { IconButton } from "./IconButton";
import { DialogLayer } from "./layer";
import { Menu } from "./Menu";
import { Picker } from "./Picker";

// A portal draws nothing without a browser, so the library's parts are stood in for by
// ones that write down where they were told to draw.
const { Portal, Positioner, Through } = vi.hoisted(() => ({
  Portal: (props: { container?: { id: string }; children?: ReactNode }) => (
    <div data-in={props.container?.id ?? "page"}>{props.children}</div>
  ),
  Positioner: (props: { positionMethod?: string; children?: ReactNode }) => (
    <div data-at={props.positionMethod ?? "absolute"}>{props.children}</div>
  ),
  Through: (props: { children?: unknown }) => <>{typeof props.children === "function" ? null : (props.children as ReactNode)}</>,
}));

vi.mock("@base-ui/react/select", () => ({
  Select: {
    Root: Through,
    Trigger: Through,
    Value: Through,
    Icon: Through,
    Portal,
    Positioner,
    Popup: Through,
    Group: Through,
    GroupLabel: Through,
    Item: Through,
    ItemText: Through,
    ItemIndicator: Through,
  },
}));
vi.mock("@base-ui/react/menu", () => ({
  Menu: { Root: Through, Trigger: Through, Portal, Positioner, Popup: Through, Item: Through, Separator: Through },
}));
vi.mock("@base-ui/react/tooltip", () => ({
  Tooltip: { Root: Through, Trigger: Through, Portal, Positioner, Popup: Through },
}));

const dialog = { id: "the-dialog" } as HTMLElement;
const inDialog = (element: ReactElement) =>
  renderToStaticMarkup(<DialogLayer.Provider value={dialog}>{element}</DialogLayer.Provider>);

describe.each([
  ["a list", <Picker label="Model" value="a" options={[{ value: "a", label: "A" }]} onChange={() => {}} />],
  ["a menu", <Menu trigger={<button type="button" />} entries={[]} />],
  ["a hint", <IconButton label="Close" icon={null} />],
])("%s opened from a dialog", (_, element) => {
  it("is drawn inside it, so it is not behind it, and is not cut off at its edge", () => {
    expect(inDialog(element)).toContain('data-in="the-dialog"');
    expect(inDialog(element)).toContain('data-at="fixed"');
  });

  it("is drawn on the page when there is no dialog", () => {
    expect(renderToStaticMarkup(element)).toContain('data-in="page"');
  });
});
