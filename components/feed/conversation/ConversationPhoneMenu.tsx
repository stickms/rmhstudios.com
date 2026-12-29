/**
 * The conversation head's "…" on a phone (Meniscus, Messages): the head keeps the name, Call and this one menu on a
 * single row, and Pin, Mute, Group call and Chat options are named rows here, so the head never wraps to a second row.
 * From 640px the head shows them as its own acts (ConversationHeader).
 */
import { lazy, Suspense, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Bell, BellOff, MoreHorizontal, Pin, PinOff, SlidersHorizontal, UsersRound } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { MenuItem, MenuSeparator } from '@/components/ui/menu';
import { GroupCallInviteDialog, type InvitablePerson } from '@/components/groupcall/GroupCallInviteDialog';
import { MuteChoiceItems, useDmMute } from '@/components/messages/MuteConversationControl';
import { usePinConversation } from '@/components/messages/PinConversationItem';
import { groupCallSupported } from '@/lib/groupcall/support';
import { holderBusy } from '@/lib/call/held';
import { isGroupCallBusy } from '@/lib/groupcall/state';
import { startGroupCall, useGroupCallStore } from '@/lib/groupcall/store';
import type { ChatRef } from '@/lib/chat-plus/types';

const ChatOptionsSheet = lazy(() => import('@/components/chat-plus/ChatOptionsSheet'));

export function ConversationPhoneMenu({
  conversationId,
  chat,
  person,
}: {
  conversationId: string;
  chat: ChatRef;
  person: InvitablePerson;
}) {
  const { t } = useTranslation('feed');
  const { t: tPush } = useTranslation('message-push');
  const { t: tCall } = useTranslation('c-groupcall');
  const { t: tChat } = useTranslation('f-messaging');
  const triggerRef = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const [muteOpen, setMuteOpen] = useState(false);
  const [groupOpen, setGroupOpen] = useState(false);
  const [optionsOpen, setOptionsOpen] = useState(false);
  const pin = usePinConversation(conversationId);
  const mute = useDmMute(conversationId);
  const groupBusy = useGroupCallStore((state) => isGroupCallBusy(state)) || holderBusy();
  const canGroupCall = typeof window !== 'undefined' && groupCallSupported();
  const run = (fn: () => void) => () => {
    setOpen(false);
    fn();
  };

  return (
    <>
      <Button
        ref={triggerRef}
        variant="ghost"
        size="icon"
        aria-label={t('conversation-more', { defaultValue: 'More for this conversation' })}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <MoreHorizontal aria-hidden />
      </Button>
      <AnchoredMenu
        open={open}
        onClose={() => setOpen(false)}
        anchorRef={triggerRef}
        label={t('conversation-more', { defaultValue: 'More for this conversation' })}
        className="w-64"
      >
        <MenuItem icon={pin.pinned ? PinOff : Pin} disabled={pin.pending} onSelect={run(pin.toggle)}>
          {pin.label}
        </MenuItem>
        {mute.mutedUntil ? (
          <MenuItem icon={Bell} disabled={mute.pending} onSelect={run(mute.unmute)}>
            {tPush('unmute', { defaultValue: 'Turn notifications back on' })}
          </MenuItem>
        ) : (
          <MenuItem icon={BellOff} disabled={mute.pending} onSelect={run(() => setMuteOpen(true))}>
            {tPush('mute-button', { defaultValue: 'Mute notifications' })}
          </MenuItem>
        )}
        {canGroupCall ? (
          <MenuItem icon={UsersRound} disabled={groupBusy} onSelect={run(() => setGroupOpen(true))}>
            {tCall('start', { defaultValue: 'Start a group call' })}
          </MenuItem>
        ) : null}
        <MenuSeparator />
        <MenuItem icon={SlidersHorizontal} onSelect={run(() => setOptionsOpen(true))}>
          {tChat('chat-options', { defaultValue: 'Chat options' })}
        </MenuItem>
      </AnchoredMenu>
      <AnchoredMenu
        open={muteOpen}
        onClose={() => setMuteOpen(false)}
        anchorRef={triggerRef}
        label={tPush('mute-button', { defaultValue: 'Mute notifications' })}
        className="w-64"
      >
        <MuteChoiceItems
          onChoose={(choice) => {
            setMuteOpen(false);
            mute.mute(choice);
          }}
        />
      </AnchoredMenu>
      {canGroupCall ? (
        <GroupCallInviteDialog
          open={groupOpen}
          onOpenChange={setGroupOpen}
          seed={[person]}
          onConfirm={(inviteeIds) => {
            setGroupOpen(false);
            void startGroupCall({ origin: 'adhoc', inviteeIds, conversationId });
          }}
        />
      ) : null}
      {optionsOpen ? (
        <Suspense fallback={null}>
          <ChatOptionsSheet chat={chat} onClose={() => setOptionsOpen(false)} />
        </Suspense>
      ) : null}
    </>
  );
}
