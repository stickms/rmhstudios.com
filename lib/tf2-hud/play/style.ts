/** Hover colours for Play mode: a button the pointer is over takes its `armed*` colours, as in the game. */

import { mergeProps, propsFromMap, type Props } from '../kv/props';

export interface ArmedPanel {
  file: string;
  /** The entry's key. */
  name: string;
}

/** The scheme's own armed colours (`Button.ArmedTextColor` …), for a button that names none. */
export const SCHEME_ARMED = { fg: 'Button.ArmedTextColor', bg: 'Button.ArmedBgColor' } as const;

/** `props` as the game draws a button the pointer is on. */
export function armedProps(props: Props, scheme?: { fg: string; bg: string }): Props {
  const over: Record<string, string> = {};
  const fg = props.get('armedfgcolor_override') ?? scheme?.fg;
  const bg = props.get('armedbgcolor_override') ?? (props.bool('paintbackground', true) ? scheme?.bg : undefined);
  if (fg) {
    over.defaultfgcolor_override = fg;
    over.fgcolor_override = fg;
  }
  if (bg) {
    over.defaultbgcolor_override = bg;
    over.bgcolor_override = bg;
  }
  const border = props.get('border_armed');
  if (border) over.border_default = border;
  return Object.keys(over).length ? mergeProps(props, propsFromMap(over)) : props;
}

export function armedStyle(
  armed: ArmedPanel | null,
): ((file: string, name: string, props: Props) => Props) | undefined {
  if (!armed) return undefined;
  return (file, name, props) => (file === armed.file && name === armed.name ? armedProps(props) : props);
}
