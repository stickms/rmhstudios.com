import { Link } from'@tanstack/react-router';
import { Compass, Home } from'lucide-react';
import { Button } from '@/components/ui/button';
import { useTranslation } from'react-i18next';

/**
 * Styled, theme-aware, mobile-friendly 404 page used as the root (and site
 * layout) `notFoundComponent`. Orbit: a mono kicker, the numerals set solid in
 * ink (no gradient), and one accent action, "Go home", beside a plate for
 * Explore. Only `site-*` tokens, so it adapts when it renders inside the app
 * shell. Buttons stack on small screens and sit in a row from `sm` up.
 */
export function NotFound() {
 const { t } = useTranslation('common');

 return (
 <div className="error-page flex min-h-dvh w-full flex-col items-center justify-center bg-site-bg px-6 py-16 text-center">
 <div className="flex w-full max-w-2xl flex-col items-center gap-8 py-8 sm:py-12">
 <div className="space-y-3">
 <p className="font-(family-name:--site-font-mono) text-xs tracking-[0.08em] text-site-text-muted uppercase">
 {t('notFound.kicker', { defaultValue: 'Error 404' })}
 </p>
 <p
 aria-hidden="true"
 className="text-8xl font-semibold leading-none tracking-[-0.06em] text-site-text sm:text-9xl"
 >
 404
 </p>
 <h1 className="text-2xl font-bold tracking-tight text-site-text sm:text-3xl">
 {t('notFound.title', { defaultValue:'Page not found'})}
 </h1>
 <p className="mx-auto max-w-md text-sm leading-relaxed text-site-text-muted sm:text-base">
 {t('notFound.body', {
 defaultValue:
"The page you’re looking for doesn’t exist, moved, or never did. Let’s get you back on track.",
 })}
 </p>
 </div>

 <div className="flex w-full max-w-xs flex-col gap-3 sm:max-w-xl sm:flex-row sm:justify-center">
 <Button asChild variant="primary" size="lg" className="rounded-(--site-radius-pill)">
 <Link to="/">
 <Home aria-hidden="true"/>
 {t('notFound.home', { defaultValue:'Go home'})}
 </Link>
 </Button>
 {/* One link, because Explore and Search are one page now: this used to
 offer both, side by side, which was the clearest symptom of the split
 — two buttons, two icons, same destination's worth of content. */}
 <Button asChild variant="default" size="lg" className="rounded-(--site-radius-pill)">
 <Link to="/explore" search={{ q:'', tab:'top'}}>
 <Compass aria-hidden="true"/>
 {t('notFound.explore-search', { defaultValue:'Explore & search'})}
 </Link>
 </Button>
 </div>
 </div>
 </div>
 );
}

export default NotFound;
