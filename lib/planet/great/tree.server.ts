/** What lies under each place on the great globe, for one reader in one language (./tree.contract.ts). */
import { apps, games } from '@/lib/catalog';
import { isSelfExcluded } from '@/lib/economy/play-limits.server';
import { withoutRiskSurfaces } from '@/lib/economy/risk-surfaces';
import { orFallback } from '@/lib/errors/settle';
import { DEFAULT_LOCALE, type Locale } from '@/lib/i18n/config';
import { getServerI18n } from '@/lib/i18n/instances';
import { loadNamespaces } from '@/lib/i18n/resources';
import { localeCoreResources, preloadLocale } from '@/lib/i18n/resources.server';
import { listRecentGameIds } from '@/lib/playtime/playtime.server';
import type { GreatTree, Leaf } from './tree.contract';

/** Those past the core ones that the words below are in. */
const SPACES = [
  'c-daily-puzzles',
  'c-news',
  'c-rmhcoins',
  'f-dev-ai',
  'f-discovery',
  'f-economy-plus',
  'f-forecasting',
  'games-hub',
  'library',
  'message-requests',
  'toolbox',
  'user-builds',
  'admin',
];

export interface Reader {
  id: string;
  handle?: string | null;
  isAdmin: boolean;
}

/** The games this member played last, newest first. Their titles are names and stay as they are. */
async function played(id: string): Promise<Leaf[]> {
  const ids = await orFallback(listRecentGameIds(id, 4), [], { source: 'planet:recent-games' });
  return ids.flatMap((id) => {
    const title = [...games, ...apps].find((entry) => entry.id === id && !entry.unlisted && entry.href.startsWith('/'));
    return title ? [{ href: title.href, word: title.title }] : [];
  });
}

export async function greatTree(locale: Locale, reader: Reader | null): Promise<GreatTree> {
  let words = null;
  if (locale !== DEFAULT_LOCALE) {
    const [more] = await Promise.all([loadNamespaces(locale, SPACES), preloadLocale(locale)]);
    words = { ...localeCoreResources(locale), ...more };
  }
  const { t } = getServerI18n(locale, words);
  const [last, excluded] = reader ? await Promise.all([played(reader.id), isSelfExcluded(reader.id)]) : [[], false];
  const leaf = (href: string, word: string): Leaf => ({ href, word });
  const member = (...leaves: Leaf[]) => (reader ? leaves : []);
  const places: Record<string, Leaf[]> = {
    '/': [
      ...member(leaf('/share', t('feed:shell-write-post', { defaultValue: 'Write a post' }))),
      leaf('/feeds', t('f-discovery:feeds-hub-title', { defaultValue: 'Feeds' })),
      leaf('/saves', t('feed:saves-title', { defaultValue: 'Saved' })),
      leaf('/progress', t('feed:settings-nav-progress', { defaultValue: 'Progress' })),
      leaf('/calendar', t('site:calendar-title', { defaultValue: 'Calendar' })),
    ],
    '/messages': [
      leaf('/messages?tab=notifications', t('feed:inbox-tab-notifications', { defaultValue: 'Notifications' })),
      leaf('/messages?tab=groups', t('feed:inbox-tab-groups', { defaultValue: 'Groups' })),
      leaf('/messages/requests', t('message-requests:page-title', { defaultValue: 'Message requests' })),
    ],
    '/search': [
      leaf('/explore?tab=people', t('site:explore-index-people', { defaultValue: 'People' })),
      leaf('/explore?tab=tags', t('site:explore-index-tags', { defaultValue: 'Trending' })),
      leaf('/explore?tab=writing', t('site:explore-index-writing', { defaultValue: 'Writing' })),
      leaf('/explore?tab=sections', t('feed:tab-everything', { defaultValue: 'Everything' })),
    ],
    '/create': [
      leaf('/create/builds', t('feed:studio-tab-user-builds', { defaultValue: 'User Builds' })),
      leaf('/create/personas', t('feed:studio-tab-personas', { defaultValue: 'AI Personas' })),
      leaf('/create/earnings', t('feed:studio-tab-earnings', { defaultValue: 'Earnings' })),
      ...member(leaf('/create/builds/manage', t('user-builds:my-builds', { defaultValue: 'My Builds' }))),
    ],
    '/games': [
      ...last,
      leaf('/games?kind=app', t('games-hub:steam-filter-apps', { defaultValue: 'Apps' })),
      leaf(
        '/daily',
        t('c-daily-puzzles:daily-puzzles-title', {
          defaultValue: 'Daily Puzzles',
        }),
      ),
      leaf('/compete', t('site:compete-title', { defaultValue: 'Compete' })),
      leaf('/games/store', t('games-hub:steam-nav-store', { defaultValue: 'Store' })),
    ],
    '/news': [
      leaf('/news?category=World', t('c-news:cat-world', { defaultValue: 'World' })),
      leaf('/news?category=Business', t('c-news:cat-business', { defaultValue: 'Business' })),
      leaf('/news?category=Technology', t('c-news:cat-technology', { defaultValue: 'Technology' })),
      leaf('/news?category=Science', t('c-news:cat-science', { defaultValue: 'Science' })),
      leaf('/news?category=Sports', t('c-news:cat-sports', { defaultValue: 'Sports' })),
    ],
    '/library': [
      leaf('/library?view=books', t('library:cat-books', { defaultValue: 'Books' })),
      leaf('/library?view=albums', t('library:cat-albums', { defaultValue: 'Albums' })),
      leaf('/library?view=playlists', t('library:cat-playlists', { defaultValue: 'Playlists' })),
      leaf('/library?view=reads', t('library:cat-reads', { defaultValue: 'Reads' })),
      leaf('/library?view=reading', t('library:cat-reading', { defaultValue: 'My reading' })),
    ],
    '/communities': [
      leaf('/communities?tab=events', t('site:communities-tab-events', { defaultValue: 'Events' })),
      leaf('/communities?tab=spaces', t('site:communities-tab-spaces', { defaultValue: 'Spaces' })),
      ...member(leaf('/groups', t('feed:group-chats', { defaultValue: 'Group chats' }))),
    ],
    '/store': [
      leaf('/store?tab=daily', t('f-economy-plus:store-tab-daily', { defaultValue: 'Daily' })),
      leaf('/store?tab=market', t('site:store-tab-market', { defaultValue: 'Market' })),
      leaf('/store?tab=cards', t('site:store-tab-cards', { defaultValue: 'Cards' })),
      leaf('/store?tab=membership', t('site:store-tab-membership', { defaultValue: 'Membership' })),
    ],
    '/predictions': [
      leaf('/predictions?tab=games', t('c-rmhcoins:tab-games', { defaultValue: 'Games' })),
      leaf('/predictions?tab=forecasting', t('f-forecasting:tab', { defaultValue: 'Forecasting' })),
      ...member(leaf('/wallet', t('feed:nav-wallet', { defaultValue: 'Wallet' }))),
    ],
    '/developer': [
      leaf('/developer/explorer', t('site:developer-explorer', { defaultValue: 'API explorer' })),
      leaf('/developer/webhooks', t('site:developer-webhooks', { defaultValue: 'Webhooks' })),
      leaf('/developer/ai-practices', t('f-dev-ai:title', { defaultValue: 'Coding with AI' })),
    ],
    // The names of the studio's services and ventures are names (components/hubs/identities.ts).
    '/services': [
      leaf('/homes', 'RMHHomes'),
      leaf('/rmhladder', 'RMHLadder'),
      leaf('/med', 'RMH Med Schools'),
      leaf('/rmh-cars', 'RMH Cars'),
      leaf('/rmexchange', 'RMexcHange'),
    ],
    '/ventures': [
      leaf('/rmh-capital', 'RMH Capital'),
      leaf('/adaptive-intelligence', 'Adaptive Intelligence'),
      leaf('/rmh-research', 'RMH Research'),
      leaf('/elections', 'RMH Elections'),
    ],
    '/tools': [
      leaf('/tools#tools-files', t('toolbox:category-files', { defaultValue: 'Files' })),
      leaf('/tools#tools-text', t('toolbox:category-text', { defaultValue: 'Text' })),
      leaf('/tools#tools-everyday', t('toolbox:category-everyday', { defaultValue: 'Everyday' })),
      leaf('/tools#tools-time', t('toolbox:category-time', { defaultValue: 'Dates and time' })),
      leaf('/tools#tools-numbers', t('toolbox:category-numbers', { defaultValue: 'Numbers and money' })),
    ],
  };
  if (reader?.isAdmin)
    places['/admin'] = [
      leaf('/admin/reports', t('admin:moderation-queue-title', { defaultValue: 'Moderation Queue' })),
      leaf('/admin/users', t('admin:users-title', { defaultValue: 'Users' })),
      leaf('/admin/analytics', t('admin:analytics-title', { defaultValue: 'Analytics' })),
    ];
  return {
    places: Object.fromEntries(
      Object.entries(places).map(([id, leaves]) => [id, [...withoutRiskSurfaces(leaves, excluded)]]),
    ),
    toolbox: leaf('/tools', t('feed:nav-toolbox', { defaultValue: 'Toolbox' })),
    roots: [
      leaf('/explore', t('feed:search', { defaultValue: 'Search' })),
      reader
        ? leaf(`/u/${reader.handle || reader.id}`, t('feed:profile', { defaultValue: 'Profile' }))
        : leaf('/login', t('feed:shell-sign-in', { defaultValue: 'Sign in' })),
      leaf('/settings', t('feed:settings', { defaultValue: 'Settings' })),
      leaf('/help', t('site:help-title', { defaultValue: 'Help' })),
    ],
  };
}
