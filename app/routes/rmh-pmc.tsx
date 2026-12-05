import { createFileRoute } from '@tanstack/react-router';
import RmhPmcLayout from '@/components/rmh-pmc/Layout';
import '@fontsource-variable/archivo/wdth.css';
import rmhPmcCss from '@/components/rmh-pmc/rmh-pmc.css?url';

// Archivo (variable, width axis) sets the whole microsite, which is dark only
// and ignores the site's Day and Night editions. It writes no `theme-color`.
// One stylesheet carries every page, so in-site navigation never waits for a sheet.
export const Route = createFileRoute('/rmh-pmc')({
  head: () => ({
    links: [{ rel: 'stylesheet', href: rmhPmcCss }],
  }),
  component: RmhPmcLayout,
});
