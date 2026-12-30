import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { joined, titleEms } from '@/lib/title-ems';
import './home-orbit.css';

/** One line of the title, as wide as the column. A script whose letters join (Arabic, Hindi) comes as one piece. */
function Line({ text, order }: { text: string; order: number }) {
  const parts = joined(text) ? [text] : [...text];
  return (
    <span
      className="home-title__line"
      style={{ '--w': titleEms(text).toFixed(2), '--n': parts.length, '--l': order } as CSSProperties}
    >
      {parts.map((letter, i) => (
        <span key={i} style={{ '--i': i } as CSSProperties}>
          {letter === ' ' ? '\u00a0' : letter}
        </span>
      ))}
    </span>
  );
}

/**
 * Home's title: "RMH Studios Presents" as large as the column (owner, 2026-12-30), born out of one point together with
 * the space behind the page. The motion is CSS only, so it plays from the server's HTML, before any script.
 */
export function HomeTitle() {
  const { t } = useTranslation('feed');
  const lines = [
    t('home-hero-presents-a', { defaultValue: 'RMH Studios' }),
    t('home-hero-presents-b', { defaultValue: 'Presents' }),
  ];
  return (
    <h1 className="home-title" data-slot="home-title">
      <span className="sr-only">{lines.join(' ')}</span>
      <span className="home-title__art" aria-hidden="true">
        {lines.map((text, order) => (
          <Line key={order} text={text} order={order} />
        ))}
      </span>
    </h1>
  );
}
