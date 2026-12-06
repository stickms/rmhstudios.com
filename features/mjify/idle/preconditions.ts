/**
 * FR-I8 and FR-I9 as two synchronous checks. This file rides in the shell-overlays chunk, so it imports only the
 * four small modules the checks read and the constants.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { readString } from '@/lib/core/persist';
import { isLowEndCapability } from '@/lib/low-end';
import { prefersLessData } from '@/lib/network-quality';
import { IDLE_MIN_VIEWPORT, IDLE_PREF_KEY, IDLE_SUPPRESSED_PATHS } from '../engine/constants';

/** The visitor's switch (FR-I9) and the pages that never take part (FR-I7). */
export function idleAllowedByPref(): boolean {
  const path = location.pathname;
  if (IDLE_SUPPRESSED_PATHS.some((p) => path === p || path.startsWith(`${p}/`))) return false;
  const pref = readString(IDLE_PREF_KEY);
  if (pref === 'off') return false;
  if (pref === 'on') return true;
  // Automated browsers stay untouched unless a script opts in.
  return navigator.webdriver !== true;
}

function mediaPlaying(): boolean {
  for (const el of document.querySelectorAll<HTMLMediaElement>('video, audio')) {
    if (!el.paused && !el.ended) return true;
  }
  return false;
}

function textFieldFocused(): boolean {
  const el = document.activeElement;
  if (!(el instanceof HTMLElement)) return false;
  const tag = el.tagName;
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
}

/** Every condition FR-I8 lists, evaluated now. Cheap checks come first. */
export function idlePreconditionsOk(): boolean {
  const root = document.documentElement;
  if (document.visibilityState !== 'visible' || !document.hasFocus()) return false;
  if (document.fullscreenElement) return false;
  if (mediaPlaying()) return false;
  if (typeof speechSynthesis !== 'undefined' && speechSynthesis.speaking) return false;
  if (navigator.mediaSession?.playbackState === 'playing') return false;
  if (textFieldFocused()) return false;
  if (Math.min(root.clientWidth, root.clientHeight) < IDLE_MIN_VIEWPORT) return false;
  if (motionStill()) return false;
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return false;
  if (isLowEndCapability()) return false;
  if (prefersLessData()) return false;
  // A fixed layer touching a landscape iOS Safari bar tints it (ios-edge-contract).
  if (root.classList.contains('ios-webkit') && root.clientHeight <= root.clientWidth) return false;
  return true;
}
