import { Menu as Base } from "@base-ui/react/menu";
import { Menubar } from "@base-ui/react/menubar";
import { MenuLines, type MenuEntry } from "./Menu";

/** One menu of the bar: its name and what it holds. `null` draws a divider. */
export interface BarMenu {
  name: string;
  entries: (MenuEntry | null)[];
}

/**
 * The row of menus along the top of the window, as in a code editor: File, Edit, View and
 * so on. With one open, moving over another opens that one, and the arrow keys walk along.
 */
export function MenuBar({ menus }: { menus: BarMenu[] }) {
  return (
    <Menubar className="menubar" aria-label="Menus">
      {menus.map((menu) => (
        <Base.Root key={menu.name}>
          <Base.Trigger className="menubar-item">{menu.name}</Base.Trigger>
          <Base.Portal>
            <Base.Positioner sideOffset={2} align="start" className="layer">
              <Base.Popup className="menu menubar-menu">
                <MenuLines entries={menu.entries} />
              </Base.Popup>
            </Base.Positioner>
          </Base.Portal>
        </Base.Root>
      ))}
    </Menubar>
  );
}
