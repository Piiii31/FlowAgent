import { Tooltip } from "@base-ui/react/tooltip";
import type { ComponentPropsWithRef, ReactNode } from "react";
import { useLayer } from "./layer";

type Props = Omit<ComponentPropsWithRef<"button">, "aria-label" | "children"> & {
  /** Said by screen readers and shown on hover. An icon alone says too little. */
  label: string;
  icon: ReactNode;
};

export function IconButton({ label, icon, className = "", ...button }: Props) {
  const layer = useLayer();
  return (
    <Tooltip.Root>
      <Tooltip.Trigger
        render={<button type="button" {...button} />}
        className={`icon-btn ${className}`}
        aria-label={label}
      >
        {icon}
      </Tooltip.Trigger>
      <Tooltip.Portal container={layer.container}>
        <Tooltip.Positioner sideOffset={6} className="layer" positionMethod={layer.positionMethod}>
          <Tooltip.Popup className="tooltip">{label}</Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}
