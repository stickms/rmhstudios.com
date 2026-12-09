/**
 * FR-I8 and FR-I9 as two synchronous checks. This file rides in the shell mounts chunk, so it imports only the
 * four small modules the checks read and the constants.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { readString } from '@/lib/core/persist';
import { isLowEndCapability } from '@/lib/low-end';
import { prefersLessData } from '@/lib/network-quality';
import { IDLE_MIN_VIEWPORT, IDLE_PREF_KEY } from '../engine/constants';

/** The visitor's switch (FR-I9) and the automated-browser rule. Which pages take part is idle/routes.ts. */
export function idleAllowedByPref(): boolean {
  const pref = readString(IDLE_PREF_KEY);
  if (pref === 'off') return false;
  if (pref === 'on') return true;
  // Automated browsers stay untouched unless a script opts in.
  return navigator.webdriver !== true;
}

/**
 * Whether this playing element is scenery: a silent film that loops behind the page with no controls of its own.
 * Nobody sits watching one, so it does not hold the takeover off.
 */
function isBackdropVideo(el: HTMLMediaElement): boolean {
  return el.tagName === 'VIDEO' && el.muted && el.loop && !el.controls;
}

function mediaPlaying(): boolean {
  for (const el of document.querySelectorAll<HTMLMediaElement>('video, audio')) {
    if (!el.paused && !el.ended && !isBackdropVideo(el)) return true;
  }
  return false;
}

const TEXT_INPUT_TYPES = new Set(['text', 'search', 'email', 'url', 'tel', 'password', 'number']);

/** Whether the visitor may be typing: a select (its popup is drawn outside the page) or a text field in use. */
export function typingInProgress(): boolean {
  const el = document.activeElement;
  if (!(el instanceof HTMLElement)) return false;
  if (el.tagName === 'SELECT') return true;
  const isInput = el.tagName === 'INPUT' && TEXT_INPUT_TYPES.has((el as HTMLInputElement).type);
  const isArea = el.tagName === 'TEXTAREA';
  if (!isInput && !isArea && !el.isContentEditable) return false;
  // A coarse pointer means an on-screen keyboard is probably open and has resized the visual viewport.
  if (matchMedia('(pointer: coarse)').matches) return true;
  // An empty field the page focused on arrival (such as a search box) is not typing.
  if (isInput || isArea) return (el as HTMLInputElement | HTMLTextAreaElement).value.length > 0;
  return (el.textContent ?? '').length > 0;
}

/** Every condition FR-I8 lists, evaluated now. Cheap checks come first. */
export function idlePreconditionsOk(): boolean {
  const root = document.documentElement;
  // A window without focus still takes part: the visitor may be looking at it from another window. A hidden
  // document cannot draw.
  if (document.visibilityState !== 'visible') return false;
  if (document.fullscreenElement) return false;
  if (mediaPlaying()) return false;
  if (typeof speechSynthesis !== 'undefined' && speechSynthesis.speaking) return false;
  if (navigator.mediaSession?.playbackState === 'playing') return false;
  if (typingInProgress()) return false;
  if (Math.min(root.clientWidth, root.clientHeight) < IDLE_MIN_VIEWPORT) return false;
  if (motionStill()) return false;
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return false;
  if (isLowEndCapability()) return false;
  if (prefersLessData()) return false;
  // A fixed layer touching a landscape iOS Safari bar tints it (ios-edge-contract).
  if (root.classList.contains('ios-webkit') && root.clientHeight <= root.clientWidth) return false;
  return true;
}
