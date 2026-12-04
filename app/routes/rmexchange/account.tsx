/** `/rmexchange/account`: the signed-in member's balance, fee tier and screen settings. Private: not indexed. */
import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { AccountView } from '@features/rmexchange/ui/Views';

export const Route = createFileRoute('/rmexchange/account')({
  head: definePage({
    path: '/rmexchange/account',
    title: 'RMexcHange Account | RMH Studios',
    description: 'Your RMexcHange balance, fee tier and trading screen settings.',
    noIndex: true,
  }),
  component: AccountView,
});
