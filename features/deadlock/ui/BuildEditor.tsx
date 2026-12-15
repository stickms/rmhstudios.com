/**
 * `/deadlock/editor`: make a build, or change one of yours (`?build=<slug>`). A draft handed over by the advisor or a
 * share code (`?draft=1`, kept in this tab's session storage) opens filled in. The hero, the name and notes, up to
 * eight phases of items picked from the game's shop, the ability order point by point, and who can see it.
 */
import { useMemo, useState } from 'react';
import { useLiveNow } from '@/components/ui/RelativeTime';
import { Link, useNavigate } from '@tanstack/react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useSession } from '@/components/session/session-context';
import { deadlockCreateBuildApi, deadlockUpdateBuildApi } from '@features/deadlock/engine/deadlock.contract';
import {
  BUILD_LIMITS,
  BUILD_VISIBILITIES,
  type BuildDraft,
  type BuildVisibility,
} from '@features/deadlock/engine/build';
import type { BuildPhase } from '@features/deadlock/engine/meta';
import { memberBuildQuery } from './queries';
import { ErrorPanel, Loading } from './parts';
import { useAssets } from './assets';
import { HeroSelect, ItemIcon } from './meta-parts';
import { SignInPanel, clearDraft, useAbilities, useStashedDraft, useVisibilityNames } from './member-builds';

export interface EditorSearch {
  build?: string;
  draft?: string;
}

export function editorSearch(raw: Record<string, unknown>): EditorSearch {
  const out: EditorSearch = {};
  if (typeof raw.build === 'string' && /^[a-z0-9]{6,16}$/.test(raw.build)) out.build = raw.build;
  if (raw.draft === '1' || raw.draft === 1) out.draft = '1';
  return out;
}

export function BuildEditorPage({ search }: { search: EditorSearch }) {
  const { t } = useTranslation('deadlock');
  const { data: session, isPending } = useSession();
  const back = search.build ? `/deadlock/editor?build=${search.build}` : '/deadlock/editor';
  if (isPending) return <Loading rows={2} />;
  if (!session?.user) {
    return (
      <>
        <h1 className="dl-title">{t('ed-title-new', { defaultValue: 'New build' })}</h1>
        <SignInPanel
          title={t('ed-signin-title', { defaultValue: 'Sign in to make builds' })}
          body={t('ed-signin-body', {
            defaultValue: 'Builds are kept on your RMH account, so you can share them and find them again.',
          })}
          back={back}
        />
      </>
    );
  }
  return search.build ? <EditExisting slug={search.build} /> : <EditNew fromDraft={search.draft === '1'} />;
}

function EditExisting({ slug }: { slug: string }) {
  const { t } = useTranslation('deadlock');
  const q = useQuery(memberBuildQuery(slug));
  if (q.isPending) return <Loading rows={3} />;
  if (q.isError) return <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />;
  const b = q.data;
  if (!b.mine || b.removed) {
    return (
      <div className="dl-panel dl-empty">
        <h1 className="dl-title">{t('ed-not-yours', { defaultValue: 'Only its owner can change this build' })}</h1>
        <Link className="dl-btn" to="/deadlock/b/$slug" params={{ slug }}>
          {t('ed-view', { defaultValue: 'See the build' })}
        </Link>
      </div>
    );
  }
  return (
    <Editor
      key={b.slug}
      slug={b.slug}
      initial={{
        heroId: b.heroId,
        name: b.name,
        description: b.description,
        phases: b.phases,
        abilityOrder: b.abilityOrder,
      }}
      initialVisibility={b.visibility}
    />
  );
}

function EditNew({ fromDraft }: { fromDraft: boolean }) {
  const { t } = useTranslation('deadlock');
  const stashed = useStashedDraft();
  // Session storage is the browser's: until the page is live, a draft hand-off shows the loading state, not a blank form.
  const live = useLiveNow() !== null;
  const draft = fromDraft ? stashed : null;
  if (fromDraft && !live) return <Loading rows={2} />;
  return (
    <Editor
      key={draft ? 'draft' : 'blank'}
      slug={null}
      initial={
        draft ?? {
          heroId: 0,
          name: '',
          description: '',
          phases: [{ name: t('ed-phase-default', { defaultValue: 'Early game' }), note: null, items: [] }],
          abilityOrder: [],
        }
      }
      initialVisibility="PRIVATE"
    />
  );
}

type Slot = 'all' | 'weapon' | 'vitality' | 'spirit';

function Editor({
  slug,
  initial,
  initialVisibility,
}: {
  slug: string | null;
  initial: BuildDraft;
  initialVisibility: BuildVisibility;
}) {
  const { t } = useTranslation('deadlock');
  const assets = useAssets();
  const vis = useVisibilityNames();
  const refusal = useRefusalText();
  const qc = useQueryClient();
  const navigate = useNavigate();
  const [draft, setDraft] = useState<BuildDraft>(initial);
  const [visibility, setVisibility] = useState<BuildVisibility>(initialVisibility);
  const [phase, setPhase] = useState(0);
  const [slot, setSlot] = useState<Slot>('all');
  const [find, setFind] = useState('');
  const [saving, setSaving] = useState(false);
  const abilities = useAbilities(draft.heroId);

  const shop = useMemo(
    () =>
      Object.values(assets.items)
        // Internal entries the game keeps in the item list (`upgrade_disarm`) are not for sale.
        .filter((i) => i.slot && i.tier && i.name && !i.name.includes('_'))
        .sort((a, b) => (a.tier ?? 0) - (b.tier ?? 0) || a.name.localeCompare(b.name)),
    [assets.items],
  );
  const needle = find.trim().toLowerCase();
  const offered = shop.filter(
    (i) => (slot === 'all' || i.slot === slot) && (!needle || i.name.toLowerCase().includes(needle)),
  );
  const current = draft.phases[Math.min(phase, draft.phases.length - 1)];
  const inPhase = new Set(current?.items.map((i) => i.itemId));
  const itemCount = draft.phases.reduce((n, p) => n + p.items.length, 0);

  const slots: Record<Slot, string> = {
    all: t('slot-all', { defaultValue: 'All' }),
    weapon: t('slot-weapon', { defaultValue: 'Weapon' }),
    vitality: t('slot-vitality', { defaultValue: 'Vitality' }),
    spirit: t('slot-spirit', { defaultValue: 'Spirit' }),
  };

  const patch = (p: Partial<BuildDraft>) => setDraft((d) => ({ ...d, ...p }));
  const patchPhase = (i: number, p: Partial<BuildPhase>) =>
    setDraft((d) => ({ ...d, phases: d.phases.map((x, j) => (j === i ? { ...x, ...p } : x)) }));

  function addItem(itemId: number) {
    const i = Math.min(phase, draft.phases.length - 1);
    const p = draft.phases[i];
    if (!p || p.items.some((x) => x.itemId === itemId) || p.items.length >= BUILD_LIMITS.itemsPerPhase) return;
    patchPhase(i, { items: [...p.items, { itemId, note: null }] });
  }

  function addPhase() {
    if (draft.phases.length >= BUILD_LIMITS.phases) return;
    setDraft((d) => ({
      ...d,
      phases: [
        ...d.phases,
        { name: t('build-phase', { defaultValue: 'Phase {{n}}', n: d.phases.length + 1 }), note: null, items: [] },
      ],
    }));
    setPhase(draft.phases.length);
  }

  function removePhase(i: number) {
    setDraft((d) => ({ ...d, phases: d.phases.filter((_, j) => j !== i) }));
    setPhase((p) => Math.max(0, p >= i ? p - 1 : p));
  }

  function changeHero(heroId: number | undefined) {
    // Ability points belong to a hero: a new hero starts the order again.
    patch({ heroId: heroId ?? 0, abilityOrder: heroId === draft.heroId ? draft.abilityOrder : [] });
  }

  async function save() {
    setSaving(true);
    try {
      const body = { ...draft, phases: draft.phases.filter((p) => p.items.length > 0) };
      const out = slug
        ? await api(deadlockUpdateBuildApi, { params: { slug }, body: { draft: body, visibility } })
        : await api(deadlockCreateBuildApi, { body: { draft: body, visibility, source: 'site' } });
      clearDraft();
      toast.success(t('ed-saved', { defaultValue: 'Build saved' }));
      void qc.invalidateQueries({ queryKey: ['deadlock', 'member-builds'] });
      void navigate({ to: '/deadlock/b/$slug', params: { slug: out.slug } });
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form
      className="dl-editor-page"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <h1 className="dl-title">
        {slug ? t('ed-title-edit', { defaultValue: 'Edit build' }) : t('ed-title-new', { defaultValue: 'New build' })}
      </h1>

      <div className="dl-panel dl-ed__basics">
        <div className="dl-form-row">
          <HeroSelect
            id="dl-ed-hero"
            label={t('ed-hero', { defaultValue: 'Hero' })}
            value={draft.heroId || undefined}
            onChange={changeHero}
            allLabel={t('ed-hero-pick', { defaultValue: 'Pick a hero' })}
          />
          <div className="dl-field">
            <label className="dl-label" htmlFor="dl-ed-name">
              {t('ed-name', { defaultValue: 'Name' })}
            </label>
            <input
              id="dl-ed-name"
              name="name"
              className="dl-input"
              value={draft.name}
              maxLength={BUILD_LIMITS.name}
              autoComplete="off"
              required
              onChange={(e) => patch({ name: e.target.value })}
            />
          </div>
        </div>
        <div className="dl-field">
          <label className="dl-label" htmlFor="dl-ed-desc">
            {t('ed-desc', { defaultValue: 'Notes' })}
          </label>
          <textarea
            id="dl-ed-desc"
            name="description"
            className="dl-input dl-textarea"
            rows={4}
            value={draft.description}
            maxLength={BUILD_LIMITS.description}
            placeholder={t('ed-desc-hint', { defaultValue: 'When to take it, what it beats, how to play it' })}
            onChange={(e) => patch({ description: e.target.value })}
          />
        </div>
      </div>

      <section className="dl-section dl-ed__phases" aria-labelledby="dl-ed-phases">
        <h2 className="dl-h2" id="dl-ed-phases">
          {t('ed-phases', { defaultValue: 'Phases' })}
          <small>
            {t('ed-items-count', {
              defaultValue_one: '{{count}} item',
              defaultValue: '{{count}} items',
              count: itemCount,
            })}
          </small>
        </h2>
        <div
          className="dl-chips"
          role="group"
          aria-label={t('ed-phase-pick', { defaultValue: 'Phase to add items to' })}
        >
          {draft.phases.map((p, i) => (
            <button
              key={i}
              type="button"
              className="dl-chip"
              aria-pressed={i === Math.min(phase, draft.phases.length - 1)}
              onClick={() => setPhase(i)}
            >
              {p.name || t('build-phase', { defaultValue: 'Phase {{n}}', n: i + 1 })}
            </button>
          ))}
          {draft.phases.length < BUILD_LIMITS.phases && (
            <button type="button" className="dl-chip" onClick={addPhase}>
              {t('ed-phase-add', { defaultValue: 'Add a phase' })}
            </button>
          )}
        </div>

        {current && (
          <PhaseEditor
            key={Math.min(phase, draft.phases.length - 1)}
            index={Math.min(phase, draft.phases.length - 1)}
            phase={current}
            canRemove={draft.phases.length > 1}
            onChange={(p) => patchPhase(Math.min(phase, draft.phases.length - 1), p)}
            onRemove={() => removePhase(Math.min(phase, draft.phases.length - 1))}
          />
        )}

        <div className="dl-panel dl-ed__shop">
          <h3 className="dl-label">
            {t('ed-shop', {
              defaultValue: 'Add to {{phase}}',
              phase: current?.name || t('build-phase', { defaultValue: 'Phase {{n}}', n: phase + 1 }),
            })}
          </h3>
          <div className="dl-form-row">
            <div className="dl-chips" role="group" aria-label={t('slot-label', { defaultValue: 'Item kind' })}>
              {(Object.keys(slots) as Slot[]).map((s) => (
                <button key={s} type="button" className="dl-chip" aria-pressed={slot === s} onClick={() => setSlot(s)}>
                  {slots[s]}
                </button>
              ))}
            </div>
            <div className="dl-field">
              <label className="dl-visually-hidden" htmlFor="dl-ed-find">
                {t('ed-find', { defaultValue: 'Find an item' })}
              </label>
              <input
                id="dl-ed-find"
                name="find"
                type="search"
                className="dl-input"
                value={find}
                autoComplete="off"
                placeholder={t('ed-find', { defaultValue: 'Find an item' })}
                onChange={(e) => setFind(e.target.value)}
              />
            </div>
          </div>
          <ul className="dl-ed__grid">
            {offered.map((i) => {
              const taken = inPhase.has(i.id);
              return (
                <li key={i.id}>
                  <button
                    type="button"
                    className="dl-ed__pick"
                    aria-pressed={taken}
                    disabled={taken}
                    onClick={() => addItem(i.id)}
                    aria-label={
                      taken
                        ? t('ed-item-in', { defaultValue: '{{name}}, already in this phase', name: i.name })
                        : t('ed-item-add', { defaultValue: 'Add {{name}}', name: i.name })
                    }
                  >
                    <ItemIcon itemId={i.id} size="sm" />
                    <span className="dl-ed__pick-name">{i.name}</span>
                  </button>
                </li>
              );
            })}
          </ul>
          {offered.length === 0 && (
            <p className="dl-muted">{t('ed-find-none', { defaultValue: 'No item by that name.' })}</p>
          )}
        </div>
      </section>

      <section className="dl-section" aria-labelledby="dl-ed-abilities">
        <h2 className="dl-h2" id="dl-ed-abilities">
          {t('mb-text-abilities', { defaultValue: 'Ability order' })}
          <small>
            {t('ed-abilities-sub', {
              defaultValue_one: '{{count}} point',
              defaultValue: '{{count}} points',
              count: draft.abilityOrder.length,
            })}
          </small>
        </h2>
        {draft.heroId === 0 ? (
          <p className="dl-muted">
            {t('ed-abilities-hero', { defaultValue: 'Pick a hero to set the ability order.' })}
          </p>
        ) : (
          <div className="dl-panel dl-ed__abilities">
            <p className="dl-muted">
              {t('ed-abilities-help', {
                defaultValue: 'Press an ability for each point, in the order you spend them.',
              })}
            </p>
            <div className="dl-form-row">
              {abilities.map((a) => (
                <button
                  key={a.id}
                  type="button"
                  className="dl-btn"
                  disabled={draft.abilityOrder.length >= BUILD_LIMITS.abilityOrder}
                  onClick={() => patch({ abilityOrder: [...draft.abilityOrder, a.id] })}
                >
                  {a.image && <img className="dl-ability-icon" src={a.image} alt="" loading="lazy" decoding="async" />}
                  {a.name}
                </button>
              ))}
            </div>
            {draft.abilityOrder.length > 0 && (
              <>
                <ol className="dl-steps">
                  {draft.abilityOrder.map((id, i) => {
                    const a = abilities.find((x) => x.id === id);
                    return (
                      <li key={i} className="dl-steps__step">
                        <span className="dl-visually-hidden">
                          {t('mb-step', { defaultValue: 'Point {{n}}: {{name}}', n: i + 1, name: a?.name ?? '' })}
                        </span>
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
                <div className="dl-form-row">
                  <button
                    type="button"
                    className="dl-btn dl-btn--quiet dl-btn--sm"
                    onClick={() => patch({ abilityOrder: draft.abilityOrder.slice(0, -1) })}
                  >
                    {t('ed-abilities-undo', { defaultValue: 'Take back the last point' })}
                  </button>
                  <button
                    type="button"
                    className="dl-btn dl-btn--quiet dl-btn--sm"
                    onClick={() => patch({ abilityOrder: [] })}
                  >
                    {t('ed-abilities-clear', { defaultValue: 'Clear the order' })}
                  </button>
                </div>
              </>
            )}
          </div>
        )}
      </section>

      <div className="dl-section dl-panel dl-ed__save">
        <div className="dl-field">
          <label className="dl-label" htmlFor="dl-ed-vis">
            {t('mb-vis-label', { defaultValue: 'Who can see it' })}
          </label>
          <select
            id="dl-ed-vis"
            name="visibility"
            className="dl-select"
            value={visibility}
            onChange={(e) => setVisibility(e.target.value as BuildVisibility)}
          >
            {BUILD_VISIBILITIES.map((v) => (
              <option key={v} value={v}>
                {vis[v]}
              </option>
            ))}
          </select>
        </div>
        <button type="submit" className="dl-btn dl-btn--brass" disabled={saving}>
          {saving ? t('ed-saving', { defaultValue: 'Saving' }) : t('ed-save', { defaultValue: 'Save build' })}
        </button>
        {slug && (
          <Link className="dl-btn dl-btn--quiet" to="/deadlock/b/$slug" params={{ slug }}>
            {t('ed-cancel', { defaultValue: 'Cancel' })}
          </Link>
        )}
      </div>
    </form>
  );
}

function PhaseEditor({
  index,
  phase,
  canRemove,
  onChange,
  onRemove,
}: {
  index: number;
  phase: BuildPhase;
  canRemove: boolean;
  onChange: (p: Partial<BuildPhase>) => void;
  onRemove: () => void;
}) {
  const { t } = useTranslation('deadlock');
  const assets = useAssets();
  const move = (from: number, to: number) => {
    if (to < 0 || to >= phase.items.length) return;
    const items = [...phase.items];
    const [it] = items.splice(from, 1);
    if (it) items.splice(to, 0, it);
    onChange({ items });
  };
  return (
    <div className="dl-panel dl-ed__phase">
      <div className="dl-form-row">
        <div className="dl-field">
          <label className="dl-label" htmlFor={`dl-ed-phase-${index}`}>
            {t('ed-phase-name', { defaultValue: 'Phase name' })}
          </label>
          <input
            id={`dl-ed-phase-${index}`}
            name="phase-name"
            className="dl-input"
            value={phase.name}
            maxLength={BUILD_LIMITS.phaseName}
            autoComplete="off"
            onChange={(e) => onChange({ name: e.target.value })}
          />
        </div>
        {canRemove && (
          <button type="button" className="dl-btn dl-btn--quiet dl-btn--danger" onClick={onRemove}>
            {t('ed-phase-remove', { defaultValue: 'Remove phase' })}
          </button>
        )}
      </div>
      <div className="dl-field">
        <label className="dl-label" htmlFor={`dl-ed-phase-note-${index}`}>
          {t('ed-phase-note', { defaultValue: 'Phase note' })}
        </label>
        <input
          id={`dl-ed-phase-note-${index}`}
          name="phase-note"
          className="dl-input"
          value={phase.note ?? ''}
          maxLength={BUILD_LIMITS.phaseNote}
          autoComplete="off"
          onChange={(e) => onChange({ note: e.target.value || null })}
        />
      </div>
      {phase.items.length === 0 ? (
        <p className="dl-muted">{t('ed-phase-empty', { defaultValue: 'Pick items from the shop below.' })}</p>
      ) : (
        <ol className="dl-ed__items">
          {phase.items.map((it, j) => {
            const name =
              assets.items[it.itemId]?.name ?? t('item-unknown', { defaultValue: 'Item {{id}}', id: it.itemId });
            return (
              <li key={it.itemId} className="dl-ed__item">
                <ItemIcon itemId={it.itemId} size="sm" />
                <span className="dl-ed__item-name">{name}</span>
                <label className="dl-visually-hidden" htmlFor={`dl-ed-note-${index}-${it.itemId}`}>
                  {t('ed-item-note', { defaultValue: 'Note on {{name}}', name })}
                </label>
                <input
                  id={`dl-ed-note-${index}-${it.itemId}`}
                  name="item-note"
                  className="dl-input dl-ed__item-note"
                  value={it.note ?? ''}
                  maxLength={BUILD_LIMITS.itemNote}
                  autoComplete="off"
                  placeholder={t('ed-item-note-hint', { defaultValue: 'Note (optional)' })}
                  onChange={(e) =>
                    onChange({
                      items: phase.items.map((x) =>
                        x.itemId === it.itemId ? { ...x, note: e.target.value || null } : x,
                      ),
                    })
                  }
                />
                <button
                  type="button"
                  className="dl-btn dl-btn--quiet dl-btn--sm"
                  disabled={j === 0}
                  onClick={() => move(j, j - 1)}
                  aria-label={t('ed-item-earlier', { defaultValue: 'Move {{name}} earlier', name })}
                >
                  ↑
                </button>
                <button
                  type="button"
                  className="dl-btn dl-btn--quiet dl-btn--sm"
                  disabled={j === phase.items.length - 1}
                  onClick={() => move(j, j + 1)}
                  aria-label={t('ed-item-later', { defaultValue: 'Move {{name}} later', name })}
                >
                  ↓
                </button>
                <button
                  type="button"
                  className="dl-btn dl-btn--quiet dl-btn--sm dl-btn--danger"
                  onClick={() => onChange({ items: phase.items.filter((x) => x.itemId !== it.itemId) })}
                  aria-label={t('ed-item-remove', { defaultValue: 'Remove {{name}}', name })}
                >
                  ✕
                </button>
              </li>
            );
          })}
        </ol>
      )}
    </div>
  );
}
