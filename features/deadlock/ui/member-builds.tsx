/**
 * Pieces the members' build pages share (the build page, the editor, My builds, the advisor and the member list on the
 * builds tab): a build's row in a list, its phases and ability order as text and icons, the sign-in prompt, and the
 * hand-off of an unsaved draft to the editor. Every word a member wrote is drawn as text, never HTML.
 */
import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useLiveNow } from '@/components/ui/RelativeTime';
import { useMemo, useSyncExternalStore } from 'react';
import { readString, removeKey, writeJson } from '@/lib/core/persist';
import { toast } from '@/lib/shared/app-toast';
import {
  normalizeBuild,
  type BuildDraft,
  type BuildTextNames,
  type BuildVisibility,
  type MemberBuildSummary,
} from '@features/deadlock/engine/build';
import type { AbilityInfo, BuildPhase } from '@features/deadlock/engine/meta';
import { abilitiesQuery } from './queries';
import { HeroIcon, useHeroName } from './assets';
import { ItemIcon, useItem } from './meta-parts';
import { useDlFormat } from './format';

/* ---------------------------------------------------------------- the draft hand-off */

const DRAFT_KEY = 'dl-build-draft';

/** Keep a draft for the editor (an advisor's suggestion) for this tab only, until a save clears it. */
export function stashDraft(draft: BuildDraft): void {
  writeJson(DRAFT_KEY, draft, { storage: 'session' });
}

export function clearDraft(): void {
  removeKey(DRAFT_KEY, { storage: 'session' });
}

const noSubscribe = () => () => {};

/**
 * The kept draft, or null. Read through `useSyncExternalStore` with an empty server snapshot, so the server's markup
 * and the hydrating render agree and the draft arrives on the render after. Anything that is no longer a build reads
 * as nothing.
 */
export function useStashedDraft(): BuildDraft | null {
  const raw = useSyncExternalStore(
    noSubscribe,
    () => readString(DRAFT_KEY, { storage: 'session' }),
    () => null,
  );
  return useMemo(() => {
    if (!raw) return null;
    try {
      const out = normalizeBuild(JSON.parse(raw));
      return out.ok ? out.draft : null;
    } catch {
      return null;
    }
  }, [raw]);
}

/* ---------------------------------------------------------------- words */

export function useVisibilityNames(): Record<BuildVisibility, string> {
  const { t } = useTranslation('deadlock');
  return {
    PRIVATE: t('mb-vis-private', { defaultValue: 'Only you' }),
    UNLISTED: t('mb-vis-unlisted', { defaultValue: 'Anyone with the link' }),
    PUBLIC: t('mb-vis-public', { defaultValue: 'Public' }),
  };
}

/** The names the plain-text export needs, for one hero's build. */
export function useBuildTextNames(heroId: number): BuildTextNames {
  const { t } = useTranslation('deadlock');
  const heroName = useHeroName();
  const item = useItem();
  const abilities = useAbilities(heroId);
  return {
    hero: heroName(heroId),
    item: (id) => item(id)?.name ?? t('item-unknown', { defaultValue: 'Item {{id}}', id }),
    abilitySlot: (id) => abilities.find((a) => a.id === id)?.slot ?? null,
    phase: (i) => t('build-phase', { defaultValue: 'Phase {{n}}', n: i + 1 }),
    abilityLine: t('mb-text-abilities', { defaultValue: 'Ability order' }),
  };
}

/** A hero's four abilities, or none while they load (or when the game's list cannot be read). */
export function useAbilities(heroId: number): AbilityInfo[] {
  const { data } = useQuery({ ...abilitiesQuery(heroId), enabled: heroId > 0 });
  return data ?? [];
}

/* ---------------------------------------------------------------- pieces */

/**
 * "Updated 3 days ago", hydration-safe: the server and the first client render show the date (a function of the time
 * alone), and the relative wording follows once the page is live (`useLiveNow`).
 */
export function Updated({ at }: { at: number }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const live = useLiveNow() !== null;
  return (
    <span>{t('build-updated', { defaultValue: 'Updated {{when}}', when: live ? f.relative(at) : f.date(at) })}</span>
  );
}

/** A build in a list: hero, name (a link to its page), owner, saves, who can see it, and its first items. */
export function MemberBuildRow({ build, showOwner = true }: { build: MemberBuildSummary; showOwner?: boolean }) {
  const { t } = useTranslation('deadlock');
  const heroName = useHeroName();
  const vis = useVisibilityNames();
  return (
    <li className="dl-panel dl-mbrow">
      <HeroIcon heroId={build.heroId} />
      <div className="dl-mbrow__body">
        <h3 className="dl-mbrow__name">
          <Link to="/deadlock/b/$slug" params={{ slug: build.slug }}>
            {build.name}
          </Link>
        </h3>
        <p className="dl-build__meta">
          <span>{heroName(build.heroId)}</span>
          {showOwner && <span>{t('mb-by', { defaultValue: 'by {{name}}', name: build.ownerName })}</span>}
          <span>
            {t('mb-saves', {
              defaultValue_one: '{{count}} save',
              defaultValue: '{{count}} saves',
              count: build.saveCount,
            })}
          </span>
          <Updated at={build.updatedAt} />
          {!showOwner && <span>{vis[build.visibility]}</span>}
          {build.removed && (
            <span className="dl-mbrow__removed">
              {t('mb-removed-short', { defaultValue: 'Removed by a moderator' })}
            </span>
          )}
        </p>
      </div>
      {build.items.length > 0 && (
        <ul
          className="dl-build__items dl-mbrow__items"
          aria-label={t('mb-first-items', { defaultValue: 'First items' })}
        >
          {build.items.map((id, i) => (
            <li key={`${id}-${i}`}>
              <ItemIcon itemId={id} size="sm" />
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

/** A build's phases, each with its note and items in order. */
export function PhaseList({ phases }: { phases: BuildPhase[] }) {
  const { t } = useTranslation('deadlock');
  return (
    <ol className="dl-build__phases">
      {phases.map((p, i) => (
        <li key={`${p.name}-${i}`} className="dl-build__phase">
          <h3 className="dl-label">{p.name || t('build-phase', { defaultValue: 'Phase {{n}}', n: i + 1 })}</h3>
          {p.note && <p className="dl-build__note">{p.note}</p>}
          <ul className="dl-build__items">
            {p.items.map((it, j) => (
              <li key={`${it.itemId}-${j}`}>
                <ItemIcon itemId={it.itemId} note={it.note} />
              </li>
            ))}
          </ul>
        </li>
      ))}
    </ol>
  );
}

/** An ability order as a row of numbered steps, each the ability's picture and slot. */
export function AbilitySteps({ heroId, order }: { heroId: number; order: number[] }) {
  const { t } = useTranslation('deadlock');
  const abilities = useAbilities(heroId);
  if (order.length === 0) return null;
  return (
    <ol className="dl-steps" aria-label={t('mb-text-abilities', { defaultValue: 'Ability order' })}>
      {order.map((id, i) => {
        const a = abilities.find((x) => x.id === id);
        const label = a
          ? t('mb-step', { defaultValue: 'Point {{n}}: {{name}}', n: i + 1, name: a.name })
          : t('mb-step-unknown', { defaultValue: 'Point {{n}}', n: i + 1 });
        return (
          <li key={i} className="dl-steps__step" title={label}>
            <span className="dl-visually-hidden">{label}</span>
            {a?.image ? (
              <img className="dl-ability-icon" src={a.image} alt="" loading="lazy" decoding="async" />
            ) : (
              <span className="dl-steps__slot" aria-hidden="true">
                {a?.slot ?? '?'}
              </span>
            )}
            <span className="dl-steps__n" aria-hidden="true">
              {i + 1}
            </span>
          </li>
        );
      })}
    </ol>
  );
}

/** A page that needs a member: a short reason and a link to sign in that comes back here. */
export function SignInPanel({ title, body, back }: { title: string; body: string; back: string }) {
  const { t } = useTranslation('deadlock');
  return (
    <div className="dl-panel dl-empty">
      <h2>{title}</h2>
      <p>{body}</p>
      <a className="dl-btn dl-btn--brass" href={`/login?callbackURL=${encodeURIComponent(back)}`}>
        {t('mb-sign-in', { defaultValue: 'Sign in' })}
      </a>
    </div>
  );
}

/** Copy text, then say so (or say what to copy by hand). */
export async function copyText(text: string, done: string, failed: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    toast.success(done);
  } catch {
    toast.error(failed);
  }
}
