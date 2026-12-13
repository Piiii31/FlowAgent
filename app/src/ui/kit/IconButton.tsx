import { Tooltip } from "@base-ui/react/tooltip";
import type { ComponentPropsWithRef, ReactNode } from "react";

type Props = Omit<ComponentPropsWithRef<"button">, "aria-label" | "children"> & {
  /** Said by screen readers and shown on hover. An icon alone says too little. */
  label: string;
  icon: ReactNode;
};

export function IconButton({ label, icon, className = "", ...button }: Props) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger
        render={<button type="button" {...button} />}
        className={`icon-btn ${className}`}
        aria-label={label}
      >
        {icon}
      </Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Positioner sideOffset={6} className="layer">
          <Tooltip.Popup className="tooltip">{label}</Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}
