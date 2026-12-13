import { Toast as Base } from "@base-ui/react/toast";
import { CircleAlert, CircleCheck, Info, X } from "../icons";
import { toastTimeout, type Toast } from "./toast";

const manager = Base.createToastManager();
const ICONS = { done: CircleCheck, error: CircleAlert, info: Info };

/** Shows a message. The same message again replaces the one already there. */
export function showToast(toast: Toast) {
  const { action } = toast;
  const id = `${toast.kind}:${toast.text}`;
  manager.add({
    id,
    type: toast.kind,
    description: toast.text,
    timeout: toastTimeout(toast) ?? 0,
    priority: toast.kind === "error" ? "high" : "low",
    actionProps: action && {
      children: action.label,
      onClick: () => {
        action.run();
        manager.close(id);
      },
    },
  });
}

export function Toaster() {
  return (
    // High enough that a new message never pushes out one still being read.
    <Base.Provider toastManager={manager} limit={4}>
      <Base.Portal>
        <Base.Viewport className="toasts">
          <List />
        </Base.Viewport>
      </Base.Portal>
    </Base.Provider>
  );
}

function List() {
  const { toasts } = Base.useToastManager();
  // Each is a small dialog to a screen reader, and a dialog needs a name.
  return toasts.map((toast) => {
    const Icon = ICONS[toast.type as Toast["kind"]] ?? Info;
    return (
      <Base.Root
        key={toast.id}
        toast={toast}
        className="toast"
        aria-label={toast.type === "error" ? "Problem" : "Message"}
      >
        <Base.Content className="toast-content">
          <Icon className="toast-icon" size={18} aria-hidden="true" />
          <Base.Description className="toast-text selectable" />
          {toast.actionProps && <Base.Action className="btn btn-small" />}
          <Base.Close className="icon-btn" aria-label="Close">
            <X size={16} aria-hidden="true" />
          </Base.Close>
        </Base.Content>
      </Base.Root>
    );
  });
}
