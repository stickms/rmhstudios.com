import { useRefusalText } from '@/components/errors/useRefusalText';
import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Pause, Play, Trash2, Workflow } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import {
  MAX_RECIPES,
  type RecipeTrigger,
  type RecipeAction,
  type RecipeView,
} from '@/lib/developer/recipes';
import { api } from '@/lib/contract/client';
import {
  createRecipeApi,
  deleteRecipeApi,
  setRecipeEnabledApi,
} from '@/lib/developer/recipes.contract';
import { recipesQuery } from '@/lib/developer/developer.queries';
import { useArrival } from '@/components/ui/arrive';

interface Options {
  games: { id: string; title: string }[];
  items: { id: string; name: string }[];
}

/** D5 — "when X then Y" recipes, on the /developer page. */
export function RecipesManager() {
  const { t } = useTranslation('f-devplatform');
  const refusalText = useRefusalText();
  const queryClient = useQueryClient();
  const query = recipesQuery();
  const { data, isError } = useQuery(query);
  // A failed read shows an empty list rather than the spinner.
  const recipes: RecipeView[] | null = data?.recipes ?? (isError ? [] : null);
  const options: Options = data?.options ?? { games: [], items: [] };
  const arrival = useArrival(recipes !== null);
  const [name, setName] = useState('');
  const [trigger, setTrigger] = useState<RecipeTrigger>('new_follower');
  const [gameId, setGameId] = useState('');
  const [itemId, setItemId] = useState('');
  const [maxPrice, setMaxPrice] = useState('');
  const [action, setAction] = useState<RecipeAction>('dm_self');
  const [discordUrl, setDiscordUrl] = useState('');
  const [busy, setBusy] = useState(false);

  const load = () => queryClient.invalidateQueries({ queryKey: query.queryKey });

  async function create() {
    setBusy(true);
    try {
      await api(createRecipeApi, {
        body: {
          name,
          trigger,
          gameId: trigger === 'new_pb' ? gameId : undefined,
          itemId: trigger === 'price_below' ? itemId : undefined,
          maxPrice: trigger === 'price_below' ? Number(maxPrice) : undefined,
          action,
          discordUrl: action === 'discord_webhook' ? discordUrl : undefined,
        },
      });
      setName('');
      setDiscordUrl('');
      await load();
    } catch (e) {
      toast.error(
        refusalText.maybe(e) ||
          t('recipes-createFailed', { defaultValue: 'Check the recipe fields and try again' }),
      );
    } finally {
      setBusy(false);
    }
  }

  async function toggle(r: RecipeView) {
    await api(setRecipeEnabledApi, { params: { id: r.id }, body: { enabled: !r.enabled } }).catch(
      () => {},
    );
    await load();
  }

  async function remove(r: RecipeView) {
    await api(deleteRecipeApi, { params: { id: r.id } }).catch(() => {});
    await load();
  }

  const ready =
    name.trim() &&
    (trigger !== 'new_pb' || gameId) &&
    (trigger !== 'price_below' || (itemId && Number(maxPrice) > 0)) &&
    (action !== 'discord_webhook' || discordUrl.trim());

  return (
    <section className="space-y-3" aria-labelledby="recipes-heading">
      <h2 id="recipes-heading" className="site-section-label flex items-center gap-2">
        <Workflow className="size-4 text-site-accent" aria-hidden />
        {t('recipes-title', { defaultValue: 'Recipes' })}
      </h2>
      <p className="text-xs text-site-text-muted">
        {t('recipes-blurb', {
          defaultValue:
            'When something happens, do something: post to a Discord channel or notify yourself. Each recipe is rate-limited, and you can keep up to {{max}}.',
          max: MAX_RECIPES,
        })}
      </p>

      <div className="space-y-3 py-3">
        <Input
          value={name}
          onChange={(e) => setName(e.target.value)}
          maxLength={80}
          aria-label={t('recipes-name', { defaultValue: 'Recipe name' })}
          placeholder={t('recipes-name', { defaultValue: 'Recipe name' })}
        />
        <div className="grid gap-2 sm:grid-cols-2">
          <Select
            id="recipe-trigger"
            aria-label={t('recipes-when', { defaultValue: 'When' })}
            value={trigger}
            onChange={(e) => setTrigger(e.target.value as RecipeTrigger)}
          >
            <option value="new_follower">
              {t('recipes-t-follower', { defaultValue: 'When someone follows me' })}
            </option>
            <option value="new_pb">
              {t('recipes-t-pb', { defaultValue: 'When I set a personal best' })}
            </option>
            <option value="price_below">
              {t('recipes-t-price', { defaultValue: 'When a market item drops below…' })}
            </option>
          </Select>
          <Select
            id="recipe-action"
            aria-label={t('recipes-then', { defaultValue: 'Then' })}
            value={action}
            onChange={(e) => setAction(e.target.value as RecipeAction)}
          >
            <option value="dm_self">{t('recipes-a-notify', { defaultValue: 'Notify me' })}</option>
            <option value="discord_webhook">
              {t('recipes-a-discord', { defaultValue: 'Post to a Discord webhook' })}
            </option>
          </Select>
        </div>
        {trigger === 'new_pb' && (
          <Select
            id="recipe-game"
            aria-label={t('recipes-game', { defaultValue: 'Game' })}
            value={gameId}
            onChange={(e) => setGameId(e.target.value)}
          >
            <option value="">{t('recipes-pickGame', { defaultValue: 'Pick a game' })}</option>
            {options.games.map((g) => (
              <option key={g.id} value={g.id}>
                {g.title}
              </option>
            ))}
          </Select>
        )}
        {trigger === 'price_below' && (
          <div className="grid gap-2 sm:grid-cols-2">
            <Select
              id="recipe-item"
              aria-label={t('recipes-item', { defaultValue: 'Item' })}
              value={itemId}
              onChange={(e) => setItemId(e.target.value)}
            >
              <option value="">{t('recipes-pickItem', { defaultValue: 'Pick an item' })}</option>
              {options.items.map((i) => (
                <option key={i.id} value={i.id}>
                  {i.name}
                </option>
              ))}
            </Select>
            <Input
              type="number"
              min={1}
              value={maxPrice}
              onChange={(e) => setMaxPrice(e.target.value)}
              aria-label={t('recipes-price', { defaultValue: 'Price in coins' })}
              placeholder={t('recipes-price', { defaultValue: 'Price in coins' })}
            />
          </div>
        )}
        {action === 'discord_webhook' && (
          <Input
            value={discordUrl}
            onChange={(e) => setDiscordUrl(e.target.value)}
            maxLength={300}
            aria-label={t('recipes-discordUrl', { defaultValue: 'Discord webhook URL' })}
            placeholder="https://discord.com/api/webhooks/…"
          />
        )}
        <div className="flex justify-end">
          <Button
            variant="default"
            size="sm"
            disabled={busy || !ready || (recipes?.length ?? 0) >= MAX_RECIPES}
            onClick={create}
          >
            {t('recipes-create', { defaultValue: 'Add recipe' })}
          </Button>
        </div>
      </div>

      {recipes === null ? (
        <ul aria-hidden>
          {[0, 1].map((i) => (
            <li key={i} className="rule-row flex items-center gap-3 py-3">
              <div className="min-w-0 flex-1">
                <div className="flex h-5 items-center">
                  <Skeleton className={i ? 'h-3.5 w-32' : 'h-3.5 w-44'} />
                </div>
                <div className="flex h-4 items-center">
                  <Skeleton className="h-3 w-40" />
                </div>
                <div className="flex h-4 items-center">
                  <Skeleton className="h-3 w-24" />
                </div>
              </div>
              <Skeleton className="size-9 shrink-0 pointer-coarse:size-11" />
              <Skeleton className="size-9 shrink-0 pointer-coarse:size-11" />
            </li>
          ))}
        </ul>
      ) : (
        <ul className={arrival}>
          {recipes.map((r) => (
            <li key={r.id} className="rule-row flex items-center gap-3 py-3">
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-semibold text-site-text">{r.name}</p>
                <p className="text-xs text-site-text-muted">
                  {r.triggerLabel} → {r.actionLabel}
                </p>
                <p className="text-xs text-site-text-muted">
                  {t('recipes-fired', {
                    defaultValue_one: 'Fired {{count}} time', defaultValue: 'Fired {{count}} times',
                    count: r.fireCount,
                  })}
                  {r.lastError ? ` · ${r.lastError}` : ''}
                </p>
              </div>
              <Button
                variant="ghost"
                size="icon-sm"
                onClick={() => toggle(r)}
                aria-label={
                  r.enabled
                    ? t('recipes-pause', { defaultValue: 'Pause recipe' })
                    : t('recipes-resume', { defaultValue: 'Resume recipe' })
                }
              >
                {r.enabled ? <Pause aria-hidden /> : <Play aria-hidden />}
              </Button>
              <Button
                variant="ghost"
                size="icon-sm"
                onClick={() => remove(r)}
                aria-label={t('recipes-delete', { defaultValue: 'Delete recipe' })}
              >
                <Trash2 aria-hidden />
              </Button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
