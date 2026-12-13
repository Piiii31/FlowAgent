import type { ReactNode } from "react";
import type { IconType } from "../icons";

/** A flow to open: a favorite or a ready-made one. Its name is the button. */
export function FlowCard(props: {
  name: string;
  about: string;
  meta: string;
  icon: IconType;
  tone: "lime" | "rose" | "amber";
  onOpen: () => void;
  /** Smaller buttons beside it, such as taking a favorite away. */
  extra?: ReactNode;
}) {
  const Icon = props.icon;
  return (
    <li className="flow-card">
      <button type="button" className="flow-card-main" onClick={props.onOpen}>
        <span className="badge" data-tone={props.tone} aria-hidden="true">
          <Icon size={18} />
        </span>
        <span className="flow-card-text">
          <strong>{props.name}</strong>
          <span className="flow-card-about">{props.about}</span>
          <span className="flow-card-meta">{props.meta}</span>
        </span>
      </button>
      {props.extra && <span className="flow-card-extra">{props.extra}</span>}
    </li>
  );
}
