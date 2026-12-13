import type { HelperState } from "../flow/helpers";
import { Check, LoaderCircle, Square, X, type IconType } from "./icons";

export const HELPER_PICTURES: Record<HelperState, IconType> = {
  working: LoaderCircle,
  done: Check,
  failed: X,
  stopped: Square,
};
