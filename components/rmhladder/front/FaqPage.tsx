/**
 * Questions (`/rmhladder/faq`): an exam paper. Ten questions in three papers (the board, your desk, your data), each a
 * native `<details>` so every answer is in the server HTML and opens without script. A question's marks are the number
 * of sentences in its answer, so the figure is true to the text, not invented. Printing opens every answer.
 */
import { useEffect, useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';

export interface FaqItem {
  id: string;
  q: string;
  a: string;
}

/** Sentences in an answer: a full stop, question or exclamation mark, then a capital letter, a digit or a quote. */
export function marksOf(answer: string): number {
  return answer.split(/(?<=[.!?])\s+(?=[A-Z0-9“"‘'])/).filter((s) => s.trim().length > 0).length;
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


const PAPERS = [
  { id: 'board', ids: ['source', 'verified', 'us', 'disappeared'] },
  { id: 'desk', ids: ['apply', 'resume', 'own'] },
  { id: 'data', ids: ['alerts', 'calendar', 'data'] },
] as const;

function Tick() {
  return (
    <svg className="lxq-tick" viewBox="0 0 20 16" aria-hidden focusable="false">
      <path d="M2 9l5 5L18 2" />
    </svg>
  );
}

export function FaqPage() {
  const { t } = useTranslation('c-rmhladder');
  const items = useFaq();
  const [read, setRead] = useState<ReadonlySet<string>>(new Set());

  const paperTitle: Record<(typeof PAPERS)[number]['id'], string> = {
    board: t('fx.bay.board', { defaultValue: 'The board' }),
    desk: t('fx.bay.desk', { defaultValue: 'Your desk' }),
    data: t('fx.bay.data', { defaultValue: 'Your data' }),
  };

  // The numbered papers, with each question's number and marks worked out from the answers.
  const papers = useMemo(() => {
    let n = 0;
    return PAPERS.map((p, pi) => ({
      ...p,
      no: pi + 1,
      questions: p.ids.map((id) => {
        const item = items.find((i) => i.id === id)!;
        n += 1;
        return { ...item, n, marks: marksOf(item.a) };
      }),
    }));
  }, [items]);
  const totalMarks = papers.reduce((s, p) => s + p.questions.reduce((m, q) => m + q.marks, 0), 0);

  // Printing the page prints the whole paper: every answer opens for the print, and closes again after.
  useEffect(() => {
    const opened: HTMLDetailsElement[] = [];
    const before = () => {
      document.querySelectorAll<HTMLDetailsElement>('.lxp-exam details:not([open])').forEach((d) => {
        d.open = true;
        opened.push(d);
      });
    };
    const after = () => {
      opened.splice(0).forEach((d) => {
        d.open = false;
      });
    };
    window.addEventListener('beforeprint', before);
    window.addEventListener('afterprint', after);
    return () => {
      window.removeEventListener('beforeprint', before);
      window.removeEventListener('afterprint', after);
    };
  }, []);

  const mark = (id: string, open: boolean) =>
    setRead((prev) => {
      if (open === prev.has(id) || !open) return prev;
      const next = new Set(prev);
      next.add(id);
      return next;
    });

  return (
    <div className="lxp-exam" data-ground="paper">
      <div className="lxq-layout">
        <div className="lxq-sheet">
          <header className="lxq-cover">
            <p className="lxq-kicker">{t('faq.kicker', { defaultValue: 'Questions' })}</p>
            <h1 className="lxq-title">{t('faq.title', { defaultValue: 'Asked on the stair.' })}</h1>
            <p className="lxq-lede">
              {t('faq.lede', {
                defaultValue:
                  'Short answers about the board, the evidence, your data, and the things the ladder will never do.',
              })}
            </p>
            <hr className="lxs-rule" aria-hidden />
            <dl className="lxq-front">
              <div>
                <dt>{t('faq.front.time', { defaultValue: 'Time allowed' })}</dt>
                <dd>{t('faq.front.timeV', { defaultValue: '2 minutes' })}</dd>
              </div>
              <div>
                <dt>{t('faq.front.marks', { defaultValue: 'Total marks' })}</dt>
                <dd>{totalMarks}</dd>
              </div>
              <div>
                <dt>{t('faq.front.papers', { defaultValue: 'Papers' })}</dt>
                <dd>3</dd>
              </div>
            </dl>
            <p className="lxq-instr">
              {t('faq.front.instr', { defaultValue: 'Answers are short. Each says what it costs you.' })}{' '}
              {t('faq.front.marksNote', { defaultValue: 'The marks in brackets are the sentences in the answer.' })}
            </p>
          </header>

          {papers.map((p, pi) => {
            const next = papers[pi + 1];
            const done = p.questions.filter((q) => read.has(q.id)).length;
            return (
              <section key={p.id} id={`paper-${p.no}`} className="lxq-paper" aria-labelledby={`paper-${p.no}-t`}>
                <h2 id={`paper-${p.no}-t`} className="lxq-paper__title">
                  <span>{t('faq.paper', { defaultValue: 'Paper {{n}}', n: p.no })}</span>
                  {paperTitle[p.id]}
                </h2>
                <ol className="lxq-list" start={p.questions[0]!.n}>
                  {p.questions.map((q) => (
                    <li key={q.id} className="lxq-item" value={q.n}>
                      <details id={q.id} className="lxq-q" onToggle={(e) => mark(q.id, e.currentTarget.open)}>
                        <summary className="lxq-q__sum">
                          <span className="lxq-q__n" aria-hidden>
                            {q.n}
                          </span>
                          <span className="lxq-q__text">{q.q}</span>
                          <span className="lxq-q__marks">
                            <span className="sr-only">
                              {t('faq.marksSr', { defaultValue: '{{count}} marks', count: q.marks })}
                            </span>
                            <span aria-hidden>[{q.marks}]</span>
                          </span>
                          <span className="lxq-q__toggle">
                            <span className="lxq-q__show">{t('faq.show', { defaultValue: 'Show answer' })}</span>
                            <span className="lxq-q__hide">{t('faq.hide', { defaultValue: 'Hide answer' })}</span>
                          </span>
                        </summary>
                        <div className="lxq-a">
                          <p className="lxq-a__label">{t('faq.answer', { defaultValue: 'Answer' })}</p>
                          <p className="lxq-a__text">{q.a}</p>
                          <p className="lxq-a__mark" aria-hidden>
                            <Tick /> [{q.marks}]
                          </p>
                        </div>
                      </details>
                    </li>
                  ))}
                </ol>
                <p className="lxq-paper__foot">
                  <span className="lxq-tally" aria-live="polite">
                    {t('faq.tally', {
                      defaultValue: '{{done}} of {{total}} read',
                      done,
                      total: p.questions.length,
                    })}
                  </span>
                  {next ? (
                    <a href={`#paper-${next.no}`} className="lxq-turn">
                      {t('faq.turnOver', { defaultValue: 'Turn over' })} <span aria-hidden>→</span>
                    </a>
                  ) : (
                    <span className="lxq-end">{t('faq.end', { defaultValue: 'End of questions' })}</span>
                  )}
                </p>
              </section>
            );
          })}

          <footer className="lxq-close">
            <h2 className="lxq-close__title">{t('faq.close.title', { defaultValue: 'Still on the landing?' })}</h2>
            <p>
              {t('faq.close.line', {
                defaultValue: 'Read how every posting is checked, step by step, with the numbers.',
              })}
            </p>
            <div className="lxq-close__actions">
              <Link to="/rmhladder/$page" params={{ page: 'how-it-works' }} className="lxq-btn" data-primary>
                {t('faq.close.how', { defaultValue: 'How it works' })}
              </Link>
              <Link to="/rmhladder/jobs" className="lxq-btn">
                {t('cta.browse', { defaultValue: 'Browse verified jobs' })}
              </Link>
              <Link to="/rmhladder/pipeline" className="lxq-btn">
                {t('cta.pipeline', { defaultValue: 'Open your pipeline' })}
              </Link>
            </div>
          </footer>
        </div>

        <aside className="lxq-slip" aria-label={t('faq.slip.label', { defaultValue: 'Papers and marks' })}>
          <p className="lxq-slip__head">{t('faq.slip.head', { defaultValue: 'Mark scheme' })}</p>
          <ol>
            {papers.map((p) => {
              const done = p.questions.filter((q) => read.has(q.id)).length;
              return (
                <li key={p.id}>
                  <a href={`#paper-${p.no}`}>
                    <span className="lxq-slip__no">{p.no}</span>
                    <span className="lxq-slip__name">{paperTitle[p.id]}</span>
                    <span className="lxq-slip__n">
                      {done}/{p.questions.length}
                    </span>
                  </a>
                </li>
              );
            })}
          </ol>
          <p className="lxq-slip__foot">
            {t('faq.slip.read', {
              defaultValue: '{{done}} of {{total}} questions read',
              done: read.size,
              total: items.length,
            })}
          </p>
        </aside>
      </div>
    </div>
  );
}
