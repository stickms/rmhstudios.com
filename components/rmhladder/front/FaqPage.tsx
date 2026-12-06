/**
 * Questions (`/rmhladder/faq`): plain answers about where the jobs come from, what "verified" means, what happens
 * to a resume and what the ladder will never do. Native `<details>` so every answer is in the server HTML and opens
 * without script.
 */
import { useTranslation } from 'react-i18next';
import { Engrave } from '../motion/Engrave';
import { CornerFiligree } from '../site/ornament';
import { Closing, PageHead } from './shared';

export interface FaqItem {
  id: string;
  q: string;
  a: string;
}

export function useFaq(): FaqItem[] {
  const { t } = useTranslation('c-rmhladder');
  return [
    {
      id: 'source',
      q: t('faq.source.q', { defaultValue: 'Where do the jobs come from?' }),
      a: t('faq.source.a', {
        defaultValue:
          'From the companies themselves: their Greenhouse, Lever, Ashby, SmartRecruiters or Workday boards, read twice a day. Nothing is copied from aggregators or other job sites, so a listing is never a repost of a repost.',
      }),
    },
    {
      id: 'verified',
      q: t('faq.verified.q', { defaultValue: 'What does “verified” mean here?' }),
      a: t('faq.verified.a', {
        defaultValue:
          'That the posting’s own page was fetched on the last run and earned at least 85 of 100 points of evidence: the official feed returned it, the title and company match, the location is in the US, and an apply button and requisition ID are present. 60 to 84 is shown as probable.',
      }),
    },
    {
      id: 'us',
      q: t('faq.us.q', { defaultValue: 'Why only roles in the United States?' }),
      a: t('faq.us.a', {
        defaultValue:
          'Because verification depends on reading locations reliably, and the classifier is built and tested for US cities, states and remote-in-US wording. A role confirmed elsewhere is marked non-US and left off.',
      }),
    },
    {
      id: 'disappeared',
      q: t('faq.disappeared.q', { defaultValue: 'A job I saved disappeared from the board. Why?' }),
      a: t('faq.disappeared.a', {
        defaultValue:
          'Its page closed, stopped loading, or no board showed it for 30 days. It stays in your pipeline with everything you wrote, marked so you know it is no longer open.',
      }),
    },
    {
      id: 'apply',
      q: t('faq.apply.q', { defaultValue: 'Does RMH Ladder apply for me?' }),
      a: t('faq.apply.a', {
        defaultValue:
          'No, and it never will. It prepares an application packet in the order the hiring system asks for fields, so you can paste rather than retype, and it sends you to the company’s own form.',
      }),
    },
    {
      id: 'resume',
      q: t('faq.resume.q', { defaultValue: 'What happens to my resume?' }),
      a: t('faq.resume.a', {
        defaultValue:
          'The file and its extracted text are stored encrypted. Your contact details are removed before any model reads it, a review only runs when you ask, and matching uses the profile only after you have confirmed what was extracted. Deleting a resume deletes every version.',
      }),
    },
    {
      id: 'own',
      q: t('faq.own.q', { defaultValue: 'Can I track a job I found somewhere else?' }),
      a: t('faq.own.a', {
        defaultValue:
          'Yes. Add it to your pipeline with its link, location, pay and deadline; up to 300 of your own. Only you can see them, and they are never added to the public board.',
      }),
    },
    {
      id: 'alerts',
      q: t('faq.alerts.q', { defaultValue: 'How often will you message me?' }),
      a: t('faq.alerts.a', {
        defaultValue:
          'Only for a new, verified job above your relevance threshold that matches none of your blocked keywords, and never twice for the same job. Quiet hours hold alerts until they end.',
      }),
    },
    {
      id: 'calendar',
      q: t('faq.calendar.q', { defaultValue: 'Can deadlines and interviews go in my calendar?' }),
      a: t('faq.calendar.a', {
        defaultValue:
          'Yes. Turn on the calendar setting and application deadlines, follow-ups and interview dates join your RMH Studios calendar feed.',
      }),
    },
    {
      id: 'data',
      q: t('faq.data.q', { defaultValue: 'Can I take my data with me, or delete it?' }),
      a: t('faq.data.a', {
        defaultValue:
          'Your account export includes your ladder data — pipeline, own jobs, offers and answers — and deleting your account erases it.',
      }),
    },
  ];
}

export function FaqPage() {
  const { t } = useTranslation('c-rmhladder');
  const items = useFaq();
  return (
    <div className="lx-front">
      <PageHead
        numeral="Tav. IV"
        kicker={t('faq.kicker', { defaultValue: 'Questions' })}
        title={t('faq.title', { defaultValue: 'Asked on the stair.' })}
        lede={t('faq.lede', {
          defaultValue:
            'Short answers about the board, the evidence, your data, and the things the ladder will never do.',
        })}
      />
      <Engrave
        as="section"
        className="lx-band"
        aria-label={t('faq.listLabel', { defaultValue: 'Questions and answers' })}
      >
        <div className="lx-faq">
          {items.map((item, i) => (
            <details key={item.id} id={item.id} className="lx-faq__item" data-rise open={i === 0 ? true : undefined}>
              <summary className="lx-faq__q">
                <CornerFiligree className="lx-faq__corner" />
                <span>{item.q}</span>
              </summary>
              <p className="lx-faq__a">{item.a}</p>
            </details>
          ))}
        </div>
      </Engrave>
      <Closing
        title={t('faq.close.title', { defaultValue: 'Still on the landing?' })}
        line={t('faq.close.line', {
          defaultValue: 'Read how every posting is checked, step by step, with the numbers.',
        })}
      />
    </div>
  );
}
