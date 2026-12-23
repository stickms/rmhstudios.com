/** Keelsong's island entry: what `app/routes/keelsong.tsx` serves, built by `vite.islands.config.ts`. */
import './island.css';
import { mountIsland } from '@/components/island/mount';
import { GameErrorBoundary } from '@/components/shared/GameErrorBoundary';
import { KeelsongPage } from './ui/KeelsongPage';

mountIsland(
  <GameErrorBoundary gameName="Keelsong">
    <KeelsongPage />
  </GameErrorBoundary>,
);
