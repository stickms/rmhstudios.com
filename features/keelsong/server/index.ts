import type { FeatureSocketServer } from '../../../server/socket-server/features';
import { handleKeelsongDisconnect, registerKeelsongHandlers } from './handlers';

/** Keelsong's crews, registered by `server/socket-server/features.ts` in the shared slot. */
const keelsong: FeatureSocketServer = {
  id: 'keelsong',
  register: registerKeelsongHandlers,
  onDisconnect: handleKeelsongDisconnect,
  skipDisconnectOnShutdown: true,
};

export default keelsong;
