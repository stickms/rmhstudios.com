import { SettingsNav } from './SettingsSection';

/**
 * The list of settings pages in the shell's margin, from 1280px (a margin takeover, components/shell/margin-takeover.ts):
 * the settings pages keep the feed's frame and the list stands where the margin's search and lists would be. Drawn on
 * the server at every width, so nothing moves when the page hydrates. Below 1280px, where the margin is not displayed,
 * the page's own copy of the list stands in the frame's empty end track.
 */
export default function SettingsMarginRail() {
  return <SettingsNav />;
}
