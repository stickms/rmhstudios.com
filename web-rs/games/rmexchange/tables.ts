/** What RMexcHange in Rust takes from the TypeScript app as data (`pnpm games:tables`). */
import { FEE_TIERS } from '@features/rmexchange/engine/fees';
import { INSTRUMENTS, SECTORS } from '@features/rmexchange/engine/instruments';

export default {
  tables: { instruments: INSTRUMENTS, sectors: SECTORS, feeTiers: FEE_TIERS },
};
