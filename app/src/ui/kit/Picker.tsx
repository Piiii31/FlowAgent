import { Select } from "@base-ui/react/select";
import type { ReactNode } from "react";
import { Check, ChevronDown } from "../icons";

export interface PickerOption {
  value: string;
  label: string;
  /** A second line, saying what choosing it means. */
  about?: string;
  art?: ReactNode;
  /** Options with the same heading are listed together under it. */
  group?: string;
  /** A small picture for that heading, taken from the first option under it. */
  groupArt?: ReactNode;
}

/** One of several, from a list that has room for a picture and a line of words.
 *  `nokey` keeps the canvas from taking Delete and Backspace typed into it. */
export function Picker(props: {
  label: string;
  value: string;
  options: PickerOption[];
  onChange: (value: string) => void;
  /** Said before the choice while the list is closed, where nothing else names it. */
  prefix?: string;
}) {
  const chosen = props.options.find((option) => option.value === props.value);
  const groups = [...new Set(props.options.map((option) => option.group))];

  return (
    <Select.Root value={props.value} onValueChange={(value) => props.onChange(String(value))}>
      <Select.Trigger className="picker nokey" aria-label={props.label}>
        {chosen?.art}
        <Select.Value className="picker-value">{() => `${props.prefix ?? ""}${chosen?.label ?? props.value}`}</Select.Value>
        <Select.Icon className="picker-arrow">
          <ChevronDown size={18} aria-hidden="true" />
        </Select.Icon>
      </Select.Trigger>
      <Select.Portal>
        <Select.Positioner className="layer" sideOffset={6} alignItemWithTrigger={false}>
          <Select.Popup className="picker-popup nokey">
            {groups.map((group) => (
              <Select.Group key={group ?? ""}>
                {group && (
                  <Select.GroupLabel className="picker-group">
                    {props.options.find((option) => option.group === group)?.groupArt}
                    {group}
                  </Select.GroupLabel>
                )}
                {props.options
                  .filter((option) => option.group === group)
                  .map((option) => (
                    <Select.Item key={option.value} value={option.value} className="picker-item">
                      {option.art}
                      <span className="min-w-0 flex-1">
                        <Select.ItemText className="picker-name">{option.label}</Select.ItemText>
                        {option.about && <span className="hint block">{option.about}</span>}
                      </span>
                      <Select.ItemIndicator className="picker-check">
                        <Check size={16} aria-hidden="true" />
                      </Select.ItemIndicator>
                    </Select.Item>
                  ))}
              </Select.Group>
            ))}
          </Select.Popup>
        </Select.Positioner>
      </Select.Portal>
    </Select.Root>
  );
}
