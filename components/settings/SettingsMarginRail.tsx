import { SettingsNav } from './SettingsSection';

/**
 * The list of settings pages in the shell's margin, from 1280px (a margin takeover, components/shell/margin-takeover.ts):
 * the settings pages keep the feed's frame and the list stands where the margin's search and lists would be. Its own
 * chunk, fetched only where the margin is displayed. Below 1280px the page's own copy of the list stands in the frame's empty end track.
 */
export default function SettingsMarginRail() {
  return <SettingsNav />;
}
