/**
 * Talking: the chat (HudChat — recent lines fade after twelve seconds; Y opens
 * "Say :", U opens "Say (TEAM) :", Enter sends, Esc cancels) and the voice
 * menus (Z, X, C — eight lines each, 1–8 to speak, 0 or Esc to close).
 *
 * The HUD's canvas draws both (custom-hud/chat.ts, hud-elements.ts). The chat's
 * entry is a real field here all the same, laid over the place TF2 puts it, and
 * the lines and the menu stay in the document for screen readers.
 */

import { useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { X } from 'lucide-react';
import type { HudChatLine } from '@/lib/tf2-game/client/hud-state';
import { CHAT_TIME, chatLayout, chatRuns } from '@/lib/tf2-game/client/custom-hud/chat';
import type { PreparedHud } from '@/lib/tf2-game/client/custom-hud/renderer';
import { TF2_LIMITS } from '@/lib/tf2-game/net/events';
import { useMenuNav } from '../menu-nav';
import { useVoiceMenus } from '../strings';
import { NO_INSETS, safeScreen, useHudContext, usePanelStyle } from '../use-hud';

export function Chat({
  lines,
  now,
  input,
  onSend,
  onClose,
  strings,
  hud = null,
  hidden = false,
  touch = false,
}: {
  lines: HudChatLine[];
  now: number;
  /** Open input mode, or null when the chat is just the recent lines. */
  input: 'all' | 'team' | null;
  onSend: (text: string, teamOnly: boolean) => void;
  onClose: () => void;
  /** The HUD's language strings. */
  strings: ReadonlyMap<string, string>;
  /** The HUD whose canvas draws the lines, or null: they are drawn here. */
  hud?: PreparedHud | null;
  /** The scoreboard is up: nothing of the chat shows. */
  hidden?: boolean;
  /** Touch controls: a close button beside the field (there is no Esc key). */
  touch?: boolean;
}) {
  const { t } = useTranslation('c-tf2-game');
  const panel = usePanelStyle('HudChat');
  const { screen, safe = NO_INSETS } = useHudContext();
  const [draft, setDraft] = useState('');
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (input) field.current?.focus({ preventScroll: true });
  }, [input]);

  // Where the HUD's files put the entry, in CSS pixels.
  const entry = useMemo<CSSProperties | undefined>(() => {
    if (!hud) return undefined;
    const box = chatLayout({ source: hud.source, chatScheme: hud.chatScheme, screen: safeScreen(screen, safe) });
    return {
      left: safe.left + box.input.x,
      top: safe.top + box.input.y,
      width: box.input.w,
      height: box.input.h,
      fontFamily: `${box.font.fontName}, sans-serif`,
      fontSize: Math.round(box.font.px * 0.82),
      fontWeight: box.font.weight || 400,
    };
  }, [hud, screen, safe]);

  if (!panel && !hud) return null;
  const quiet = !!hud || hidden;
  const shown = input ? lines.slice(-30) : lines.filter((l) => now - l.at <= CHAT_TIME).slice(-6);
  const log = (
    <div
      className={quiet ? 'sr-only' : 'tf2g-chat-lines'}
      role="log"
      aria-live="polite"
      aria-label={t('chat_aria', { defaultValue: 'Chat' })}
    >
      {shown.map((l) => (
        <div key={l.id} className={`tf2g-chat-line tf2g-team-${l.team}${l.system ? ' tf2g-chat-system' : ''}`}>
          {chatRuns(l, strings).map(([text, tint], i) => (tint === 'name' ? <b key={i}>{text}</b> : <span key={i}>{text}</span>))}
        </div>
      ))}
    </div>
  );
  const cancel = () => {
    setDraft('');
    onClose();
  };
  const form = input ? (
    <form
      className="tf2g-chat-input"
      data-drawn={hud ? true : undefined}
      style={entry}
      onSubmit={(e) => {
        e.preventDefault();
        const text = draft.trim();
        if (text) onSend(text, input === 'team');
        cancel();
      }}
    >
      <label htmlFor="tf2g-chat-field">
        {input === 'team'
          ? (strings.get('chat_say_team') ?? t('chat_say_team', { defaultValue: 'Say (TEAM) :' }))
          : (strings.get('chat_say') ?? t('chat_say', { defaultValue: 'Say :' }))}
      </label>
      <input
        id="tf2g-chat-field"
        ref={field}
        value={draft}
        maxLength={TF2_LIMITS.CHAT_MAX_LENGTH}
        autoComplete="off"
        enterKeyHint="send"
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') {
            e.preventDefault();
            cancel();
          }
        }}
      />
      {touch ? (
        <button type="button" className="tf2g-chat-close" aria-label={t('chat_close', { defaultValue: 'Close chat' })} onClick={cancel}>
          <X aria-hidden="true" />
        </button>
      ) : null}
    </form>
  ) : null;

  if (quiet)
    return (
      <>
        {log}
        {form}
      </>
    );
  return (
    <div className="tf2g-panel" style={panel}>
      <div className="tf2g-chat" data-open={input !== null}>
        {log}
        {form}
      </div>
    </div>
  );
}

export function VoiceMenu({
  menu,
  onPick,
  onClose,
  drawn = false,
}: {
  menu: 0 | 1 | 2;
  onPick: (item: number) => void;
  onClose: () => void;
  /** The HUD's canvas shows the menu: it stays here for screen readers, and the number keys pick. */
  drawn?: boolean;
}) {
  const { t } = useTranslation('c-tf2-game');
  const menus = useVoiceMenus();
  const style = usePanelStyle('HudMenu');
  const ref = useRef<HTMLDivElement>(null);
  useMenuNav(ref, !drawn, onClose, { focusFirst: false });
  if (!style && !drawn) return null;
  const m = menus[menu];
  const tab = drawn ? -1 : undefined;
  return (
    <div className={drawn ? 'sr-only' : 'tf2g-panel tf2g-interactive'} style={drawn ? undefined : style}>
      <div ref={ref} className="tf2g-menu-list" role="menu" aria-label={m.title}>
        <div className="tf2g-menu-box">
          <div className="tf2g-menu-title">{m.title}</div>
          {m.items.map((label, i) => (
            <button key={i} type="button" role="menuitem" className="tf2g-menu-item" data-menu-item tabIndex={tab} onClick={() => onPick(i)}>
              <kbd>{i + 1}.</kbd>
              <span>{label}</span>
            </button>
          ))}
          <button type="button" role="menuitem" className="tf2g-menu-item" data-menu-item tabIndex={tab} onClick={onClose}>
            <kbd>0.</kbd>
            <span>{t('menu_cancel', { defaultValue: 'Cancel' })}</span>
          </button>
        </div>
      </div>
    </div>
  );
}
