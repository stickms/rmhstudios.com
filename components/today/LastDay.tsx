import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { DigestLink, DigestPayload } from '@/lib/discovery/schema';
import { dayDate } from './sheet-face';
import './today.css';

function Column({ title, items }: { title: string; items: DigestLink[] }) {
  if (!items.length) return null;
  return (
    <section>
      <h3 className="t-label">{title}</h3>
      <ul>
        {items.map((it) => (
          <li key={it.href}>
            <Link to={it.href} className="td-story">
              <span dir="auto">{it.title}</span>
              {it.meta && <span className="t-meta">{it.meta}</span>}
            </Link>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The last 24 hours on the site, from the daily digest: the best post at the size it earned, then the rest. */
export function LastDay({ digest }: { digest: DigestPayload }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const [lead, ...posts] = digest.topPosts;
  const tags = digest.trendingTags;
  const loudest = Math.max(1, ...tags.map((tag) => Number(tag.meta) || 0));
  const empty = !lead && !digest.newBuilds.length && !digest.newLibrary.length && !digest.news.length;
  return (
    <section className="td-block td-last" aria-labelledby="td-last-title">
      <div className="td-block__head">
        <h2 className="t-heading" id="td-last-title">
          {t('last-day-title', { defaultValue: 'The last 24 hours' })}
        </h2>
        <span className="t-meta">{fmt.date(dayDate(digest.day), { day: 'numeric', month: 'long', timeZone: 'UTC' })}</span>
      </div>
      {empty && (
        <p className="t-body text-site-text-muted">
          {t('last-day-empty', { defaultValue: 'Nothing new in the last day. The page is written again at 05:05 UTC.' })}
        </p>
      )}
      {lead && (
        <Link to={lead.href} className="td-lead">
          <span className="td-lead__words" dir="auto">
            {lead.title}
          </span>
          {lead.meta && <span className="t-meta">{lead.meta}</span>}
        </Link>
      )}
      {posts.length > 0 && (
        <ul className="td-posts">
          {posts.map((it) => (
            <li key={it.href}>
              <Link to={it.href} className="td-story td-story--post">
                <span dir="auto">{it.title}</span>
                {it.meta && <span className="t-meta">{it.meta}</span>}
              </Link>
            </li>
          ))}
        </ul>
      )}
      <div className="td-columns">
        <Column title={t('today-news', { defaultValue: 'News' })} items={digest.news} />
        <Column title={t('today-builds', { defaultValue: 'New builds' })} items={digest.newBuilds} />
        <Column title={t('today-library', { defaultValue: 'New in the library' })} items={digest.newLibrary} />
      </div>
      {tags.length > 0 && (
        <ul className="td-tags" aria-label={t('today-tags', { defaultValue: 'Trending tags' })}>
          {tags.map((tag) => (
            <li key={tag.href}>
              <Link
                to={tag.href}
                className="td-tag"
                style={{ '--loud': Math.sqrt((Number(tag.meta) || 0) / loudest) } as React.CSSProperties}
              >
                {tag.title}
              </Link>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
