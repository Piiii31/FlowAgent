import { useEffect, useState, useSyncExternalStore } from "react";
import { CircleAlert, CircleCheck, Info, X } from "../icons";
import { currentNotice, hideNotice, noticeLife, subscribeNotice, type Notice } from "./notices";

const ICONS = { done: CircleCheck, failed: CircleAlert, info: Info };

/** The card itself. It says what happened, and does not take the keys. */
export function NoticeView(props: { notice: Notice; leaving: boolean; onClose: () => void }) {
  const { notice } = props;
  const Icon = ICONS[notice.kind];
  return (
    <div
      className="notice"
      role="status"
      aria-live="polite"
      data-kind={notice.kind}
      data-leaving={props.leaving || undefined}
    >
      <span className="notice-badge" aria-hidden="true">
        <Icon size={20} />
      </span>
      <div className="notice-text selectable">
        <strong>{notice.title}</strong>
        {notice.text && <span>{notice.text}</span>}
      </div>
      {notice.action && (
        <button
          type="button"
          className="btn btn-small btn-primary"
          onClick={() => {
            notice.action!.run();
            props.onClose();
          }}
        >
          {notice.action.label}
        </button>
      )}
      <button type="button" className="icon-btn" aria-label="Close" onClick={props.onClose}>
        <X size={16} aria-hidden="true" />
      </button>
    </div>
  );
}

/** Slides down from above the window, stays a while, and slides back up. */
export function NoticeWidget() {
  const notice = useSyncExternalStore(subscribeNotice, currentNotice, currentNotice);
  const [shown, setShown] = useState<Notice | null>(notice);
  const [leaving, setLeaving] = useState(false);
  const [paused, setPaused] = useState(false);

  // While it slides away it keeps showing what it said.
  useEffect(() => {
    if (notice) {
      setShown(notice);
      setLeaving(false);
      return;
    }
    setLeaving(true);
    const gone = setTimeout(() => setShown(null), 320);
    return () => clearTimeout(gone);
  }, [notice]);

  // It goes by itself, unless someone is reading it.
  useEffect(() => {
    if (!notice || paused) return;
    const timer = setTimeout(() => hideNotice(notice.id), noticeLife(notice.kind));
    return () => clearTimeout(timer);
  }, [notice, paused]);

  if (!shown) return null;
  return (
    <div
      className="notice-layer"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={() => setPaused(false)}
    >
      <NoticeView notice={shown} leaving={leaving} onClose={() => hideNotice(shown.id)} />
    </div>
  );
}
