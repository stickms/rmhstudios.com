import { Suspense, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { BarChart3, ImagePlus, MoreHorizontal, Sparkles } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { GifIcon } from '@/components/ui/gif-icon';
import { SpineItem } from '@/components/ui/spine';
import { ArrivalSuspense, useArrival } from '@/components/ui/arrive';
import { preloadable } from '@/components/ui/preloadable';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { cn } from '@/lib/utils';
import { useResolvedUser, useSession } from '@/components/Providers';
import { COMPOSER_FIELD_CLASS, COMPOSER_WIDE_TOOL_CLASS, ComposerRow, ComposerTool } from './compose/ComposerRow';
import { takeServerComposerRow } from './home-composer-server-row';

/**
 * The signed-in composer (./HomeComposerSignedIn.tsx): the light row, its submit path, drafts and quick actions.
 *
 * Lazy, so the home page's critical path no longer carries it for the visitors who never see it: everyone signed out,
 * which is most first visits and every page the edge serves from its cache (low-bandwidth audit, 2026-11-18). Signed
 * in, the server still renders the row in full; while its code loads the server's markup stays in place (React
 * hydrates the boundary when the chunk arrives), so nothing moves. On a client navigation before the chunk has
 * loaded, the fallback is the same row drawn from the light parts (`ComposerRowPlaceholder`), and once the chunk is in
 * memory `preloadable` renders it straight away instead of suspending for a frame on every return to the home page.
 */
const HomeComposerSignedIn = preloadable(() => import('./HomeComposerSignedIn'));

/**
 * The signed-in row while its code loads on a client navigation: `ComposerRow` itself (the 28px avatar with the
 * person's picture, the field's 36px line with its placeholder, the five quick actions and Post), so it is the
 * composer's 105px from the first frame and only the controls' wiring arrives. The field is a stand-in with the field's
 * own classes, not a control that would drop what was typed into it; the tools are out of the tab order until the real
 * ones replace them. Post looks as the real one does with an empty field: disabled.
 */
export function ComposerRowPlaceholder() {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const { resolved } = useResolvedUser();
  const name = resolved?.name || session?.user.name || null;
  const image = resolved?.image || session?.user.image || null;
  const tool = (icon: typeof ImagePlus, label: string, className?: string) => (
    <ComposerTool icon={icon} label={label} tabIndex={-1} aria-hidden className={className} />
  );
  return (
    <SpineItem dot={false} className="home-composer" data-slot="home-composer">
      <LoadingStatus label={t('loading-composer', { defaultValue: 'Loading the composer…' })} />
      <ComposerRow
        image={image}
        name={name}
        aria-hidden
        field={
          <div className={COMPOSER_FIELD_CLASS}>
            <span className="text-site-text-muted">
              {t('compose-prompt-home', { defaultValue: 'What are you making today?' })}
            </span>
          </div>
        }
        tools={
          <>
            {tool(ImagePlus, t('menu-add-image', { defaultValue: 'Add Image' }))}
            {tool(GifIcon, t('menu-add-gif', { defaultValue: 'Add GIF' }), COMPOSER_WIDE_TOOL_CLASS)}
            {tool(BarChart3, t('menu-create-poll', { defaultValue: 'Create Poll' }), COMPOSER_WIDE_TOOL_CLASS)}
            {tool(Sparkles, t('compose-ai-tools', { defaultValue: 'AI tools' }))}
            {tool(MoreHorizontal, t('compose-post-options', { defaultValue: 'Post options' }))}
          </>
        }
        post={
          <Button type="button" variant="primary" size="compact" disabled tabIndex={-1}>
            {t('post-button', { defaultValue: 'Post' })}
          </Button>
        }
      />
    </SpineItem>
  );
}

/**
 * The home composer row: the first item on the spine, dotless (P3). Signed out it is a one-line sign-in prompt in the
 * same place and the same height (plan section 18, D6): the prompt itself is the link to sign in. Signed
 * in it is the composer, described on ./HomeComposerSignedIn.tsx. While the session is still unknown (only when the
 * server could not resolve it: a signed-in visitor's session is known on the server's first frame) the row holds the
 * sign-in prompt's height empty, which is what a visitor with no session sees on that path.
 */
export function HomeComposer() {
  const { t } = useTranslation('feed');
  const { data: session, isPending } = useSession();
  // Steel M9: when the session resolves on the client, what replaces the empty row fades in.
  const arrival = useArrival(!isPending);
  // On a first load: the row the server drew, which the fallback below repeats (./home-composer-server-row.ts has why).
  // Read once per instance so the tree below never changes shape after the first render.
  const [serverRow] = useState(takeServerComposerRow);

  if (session && serverRow !== null) {
    return (
      // No fade: the fallback is the same row, so what replaces it must not fade in from nothing.
      <Suspense
        fallback={
          <SpineItem
            dot={false}
            className="home-composer"
            data-slot="home-composer"

            suppressHydrationWarning
            dangerouslySetInnerHTML={{ __html: serverRow }}
          />
        }
      >
        <HomeComposerSignedIn arrival={arrival} />
      </Suspense>
    );
  }

  if (session) {
    return (
      // `wrap={false}`: the spine styles its direct children, so the row takes the fade
      // itself (useSuspenseArrival in ./HomeComposerSignedIn) instead of a wrapper.
      <ArrivalSuspense wrap={false} fallback={<ComposerRowPlaceholder />}>
        <HomeComposerSignedIn arrival={arrival} />
      </ArrivalSuspense>
    );
  }

  return (
    <SpineItem dot={false} className="home-composer" data-slot="home-composer">
      {isPending ? (
        <div className="home-composer__row">
          <LoadingStatus />
        </div>
      ) : (
        <div className={cn('home-composer__row', arrival)}>
          {/* The prompt is the link (no pill): the bar already holds the view's Sign in pill, and a second and third
              one on the same screen said the same thing three times. */}
          <Link to="/login" search={{ callbackURL: undefined }} className="home-composer__prompt">
            {t('sign-in-prompt', { defaultValue: 'Sign in to post RMHarks' })}
          </Link>
        </div>
      )}
    </SpineItem>
  );
}
