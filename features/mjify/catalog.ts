import type { AppInfo } from '@/lib/catalog/types';

const entry: AppInfo = {
  id: 'mjify',
  order: 137,
  title: 'MJify',
  description: 'Turn any image into Marlon Jack.',
  longDescription:
    'MJify rearranges the pixels of any picture into Marlon Jack, cell by cell, and plays the move back as a morph you can reverse, draw into or save as a GIF. Pick a preset or bring an image of your own. It also runs on the site itself: leave a page alone for a while and its center starts to marlonjackify.',
  href: '/mjify',
  status: 'New',
  cta: 'Open MJify',
  isSteam: false,
  gradient: 'from-slate-700 via-stone-600 to-amber-700',
  iconName: 'ScanFace',
  color: 'from-slate-700/20 to-amber-700/20 hover:border-slate-500/50',
  tags: ['Image', 'Morph', 'Tool', 'New'],
  // Art: scripts/game-art/mjify.mjs (all four pictures, from the owner-supplied portrait).
  imagePath: '/images/games/mjify.webp',
  bannerPath: '/images/games/banners/mjify.webp',
  logoPath: '/images/games/logos/mjify.webp',
  iconPath: '/images/games/icons/mjify.webp',
  authGate: false,
  // A page under the site shell, drawn in the --site-* tokens (Steel), so keep the site theme class applied.
  usesSiteTheme: true,
};

export default entry;
