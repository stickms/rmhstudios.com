import { createFileRoute } from '@tanstack/react-router';
import HistoryPage from '@/components/rmh-capital/HistoryPage';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-capital/history';
const TITLE = 'History — RMH Capital';
const DESC =
  'From the Medici branches and Pacioli’s ledger to Glass–Steagall and Basel III: the idea behind RMH Capital, and the firm’s own short record.';

export const Route = createFileRoute('/rmh-capital/history')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH)],
  }),
  component: HistoryPage,
});
