import type { AppInfo } from '@/lib/catalog/types';

const entry: AppInfo = {
  id: 'rmexchange',
  order: 136,
  title: 'RMexcHange',
  description: 'Day-trade 20 parody stocks and 3 RMH coins on a live, simulated exchange.',
  longDescription:
    'RMexcHange is a simulated stock and crypto exchange in play money. Twenty parody stocks and three RMH cryptos trade against a real limit order book kept liquid by five competing market-making firms. Trade from a TradingView-style screen or from code through the REST and WebSocket API, and climb the monthly leaderboard by return. RMHUSD cannot be bought, sold or turned into RMH Coins.',
  href: '/rmexchange',
  status: 'Beta',
  cta: 'Open RMexcHange',
  isSteam: false,
  gradient: 'from-emerald-600 via-slate-700 to-rose-600',
  iconName: 'ChartCandlestick',
  color: 'from-emerald-600/20 to-rose-600/20 hover:border-emerald-600/50',
  tags: ['Trading', 'Simulation', 'API', 'Beta'],
  // Art: scripts/game-art/rmexchange.mjs (card and icon; the banner and logo were made with the feature).
  imagePath: '/images/games/rmexchange.webp',
  bannerPath: '/images/games/banners/rmexchange.webp',
  logoPath: '/images/games/logos/rmexchange.webp',
  iconPath: '/images/games/icons/rmexchange.webp',
  authGate: false,
  // Full-screen top-level route drawn in the --site-* tokens (Steel), so keep the site theme class applied.
  usesSiteTheme: true,
};

export default entry;
