/**
 * The board: today's verified postings as a departure board. A real table (column headers, row headers, a caption)
 * whose cells are split-flap tiles (flap.tsx). Rows come from the same two queries the old front page used: the top
 * matches and the roles expiring soon. A database that cannot answer, or one with no postings yet, prints a designed
 * row of its own instead of invented ones.
 */
import { useEffect, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { JobRow } from '@/lib/rmhladder/server/queries';
import { Cell, useBoardFlip } from './flap';
import { calm } from './calm';
import { countdown } from './next-run';
import type { LedgerData } from './ledger-data';

type Status = 'new' | 'verified' | 'probable' | 'expiring';

interface BoardRow {
  id: string;
  status: Status;
  company: string;
  role: string;
  program: string;
  city: string;
  score: number;
}

const WEEK = 7 * 24 * 3600 * 1000;

function toRow(row: JobRow, expiring: boolean, programs: Record<string, string>, remote: string): BoardRow {
  const ver = (row.latestVerification as { status?: string } | null)?.status;
  const found = row.discoveredAt ? new Date(row.discoveredAt as Date).getTime() : 0;
  const fresh = found > 0 && Date.now() - found < WEEK;
  const status: Status = expiring ? 'expiring' : fresh ? 'new' : ver === 'verified_probable' ? 'probable' : 'verified';
  const city = (row.city as string | null) ?? '';
  return {
    id: row.id as string,
    status,
    company: ((row.company as { name?: string } | null)?.name ?? '').trim(),
    role: String(row.title ?? ''),
    program: programs[row.programType as string] ?? programs.other!,
    city: row.remoteStatus === 'remote' && !city ? remote : city,
    score: Math.round(Number(row.finalRelevance) || 0),
  };
}

/** Seven pips, filled bottom-up by score: the rung meter, redrawn for the board. */
function Pips({ score }: { score: number }) {
  const filled = Math.max(0, Math.min(7, Math.ceil(score / (100 / 7))));
  return (
    <span className="lxb-pips" aria-hidden>
      {Array.from({ length: 7 }, (_, i) => (
        <i key={i} data-on={i < filled ? '' : undefined} />
      ))}
    </span>
  );
}

const BLANK_ROWS = 5;

export function Board({ data }: { data: LedgerData | null }) {
  const { t } = useTranslation('c-rmhladder');
  const ref = useRef<HTMLDivElement>(null);
  useBoardFlip(ref);

  const programs: Record<string, string> = {
    internship: t('board.prog.internship', { defaultValue: 'Intern' }),
    summer_analyst: t('board.prog.summerAnalyst', { defaultValue: 'Summer analyst' }),
    summer_associate: t('board.prog.summerAssociate', { defaultValue: 'Summer assoc.' }),
    analyst_program: t('board.prog.analyst', { defaultValue: 'Analyst' }),
    rotational_program: t('board.prog.rotational', { defaultValue: 'Rotational' }),
    new_grad: t('board.prog.newGrad', { defaultValue: 'New grad' }),
    leadership_development: t('board.prog.leadership', { defaultValue: 'Leadership' }),
    entry_level: t('board.prog.entry', { defaultValue: 'Entry level' }),
    mba: t('board.prog.mba', { defaultValue: 'MBA' }),
    other: t('board.prog.other', { defaultValue: 'Early career' }),
  };
  const statusLabel: Record<Status, string> = {
    new: t('board.status.new', { defaultValue: 'New' }),
    verified: t('board.status.verified', { defaultValue: 'Verified' }),
    probable: t('board.status.probable', { defaultValue: 'Probable' }),
    expiring: t('board.status.expiring', { defaultValue: 'Expiring' }),
  };
  const remote = t('board.remote', { defaultValue: 'Remote' });

  const top = (data?.topRows ?? []).map((r) => toRow(r, false, programs, remote));
  const expiring = (data?.expiringRows ?? []).map((r) => toRow(r, true, programs, remote)).slice(0, 4);
  const empty = top.length === 0 && expiring.length === 0;

  const head = [
    t('board.col.status', { defaultValue: 'Status' }),
    t('board.col.company', { defaultValue: 'Company' }),
    t('board.col.role', { defaultValue: 'Role' }),
    t('board.col.programme', { defaultValue: 'Programme' }),
    t('board.col.city', { defaultValue: 'City' }),
    t('board.col.score', { defaultValue: 'Fit' }),
  ];

  // Column widths come from the rows themselves, so a short column gives its width to the long ones. Company and
  // role may run to a second row of tiles before an ellipsis marks the cut.
  const widest = (pick: (r: BoardRow) => string, min: number, max: number) =>
    Math.min(max, Math.max(min, ...[...top, ...expiring].map((r) => pick(r).length)));
  const w = {
    status: 8,
    company: widest((r) => r.company, 8, 18),
    role: widest((r) => r.role, 12, 28),
    program: widest((r) => r.program, 6, 14),
    city: widest((r) => r.city || '—', 6, 13),
  };

  const renderRow = (r: BoardRow) => (
    <tr key={`${r.status}-${r.id}`} className="lxb-row" data-flip-row data-status={r.status}>
      <td className="lxb-c-status">
        <Cell text={statusLabel[r.status]} width={w.status} className={`lxb-st lxb-st--${r.status}`} />
      </td>
      <td className="lxb-c-company">
        <Cell text={r.company} width={w.company} lines={2} plain />
      </td>
      <th scope="row" className="lxb-c-role">
        <Link to="/rmhladder/jobs/$jobId" params={{ jobId: r.id }} className="lxb-link">
          <Cell text={r.role} width={w.role} lines={2} plain full={`${r.role}, ${r.company}`} />
        </Link>
      </th>
      <td className="lxb-c-prog">
        <Cell text={r.program} width={w.program} lines={2} />
      </td>
      <td className="lxb-c-city">
        <Cell text={r.city || '—'} width={w.city} lines={2} />
      </td>
      <td className="lxb-c-score">
        <Cell text={String(r.score).padStart(3, ' ')} width={3} />
        <Pips score={r.score} />
      </td>
    </tr>
  );

  return (
    <div className="lxb-board" ref={ref}>
      <table className="lxb-table">
        <caption className="sr-only">
          {t('board.caption', { defaultValue: 'The board: top matches and roles expiring soon, from the last run' })}
        </caption>
        <thead>
          <tr>
            {head.map((h, i) => (
              <th key={h} scope="col" className={`lxb-h lxb-h--${i}`}>
                {h}
              </th>
            ))}
          </tr>
        </thead>
        {empty ? (
          <tbody>
            <tr data-flip-row className="lxb-empty-row">
              <td colSpan={6}>
                <Cell
                  text={
                    data
                      ? t('board.empty.row', { defaultValue: 'Nothing on the board yet' })
                      : t('board.unavailable.row', { defaultValue: 'Could not be read just now' })
                  }
                  width={30}
                />
              </td>
            </tr>
            {Array.from({ length: BLANK_ROWS }, (_, i) => (
              <tr key={i} className="lxb-blank" aria-hidden>
                <td colSpan={6}>
                  <Cell text="" width={30} />
                </td>
              </tr>
            ))}
          </tbody>
        ) : (
          <>
            {top.length > 0 ? (
              <tbody className="lxb-top">
                <tr className="lxb-grp">
                  <th scope="rowgroup" colSpan={6}>
                    {data?.isAuthenticated
                      ? t('board.group.top', { defaultValue: 'Top matches for you' })
                      : t('board.group.topPublic', { defaultValue: 'Top matches today' })}
                  </th>
                </tr>
                {top.map(renderRow)}
              </tbody>
            ) : null}
            {expiring.length > 0 ? (
              <tbody className="lxb-exp">
                <tr className="lxb-grp">
                  <th scope="rowgroup" colSpan={6}>
                    {t('board.group.expiring', { defaultValue: 'Expiring soon' })}
                  </th>
                </tr>
                {expiring.map(renderRow)}
              </tbody>
            ) : null}
          </>
        )}
      </table>
      {empty ? null : (
        <p className="lxb-all">
          <Link to="/rmhladder/jobs" className="lxb-link-inline">
            {t('board.all', { defaultValue: 'Browse all verified jobs' })}
          </Link>
        </p>
      )}
      {empty ? (
        <p className="lxb-empty">
          {data
            ? t('board.empty.line', {
                defaultValue:
                  'No posting has passed all seven steps yet. The board fills at the next run, and the count below is where it will show.',
              })
            : t('board.unavailable.line', {
                defaultValue: 'The ledger could not be read just now. The jobs list will have it as soon as it can.',
              })}
        </p>
      ) : null}
    </div>
  );
}

/** Minutes to the next run, as flap tiles. The server prints dashes; the client fills in its own clock. */
export function NextRun() {
  const { t } = useTranslation('c-rmhladder');
  const [text, setText] = useState<string | null>(null);
  const ticks = useRef(0);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const tick = () => {
      const now = new Date();
      setText(countdown(now));
      ticks.current += 1;
      timer = setTimeout(tick, 60000 - (now.getTime() % 60000) + 50);
    };
    const onVisible = () => {
      clearTimeout(timer);
      if (!document.hidden) tick();
    };
    tick();
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', onVisible);
    };
  }, []);

  const shown = text ?? '--:--';
  const animate = ticks.current > 1 && !calm();
  return (
    <p className="lxb-next">
      <span className="lxb-next__tiles" dir="ltr" aria-hidden>
        {shown.split('').map((ch, i) => (
          <span
            key={`${i}${ch}`}
            className={ch === ':' ? 'lxb-colon' : 'lxb-fl lxb-fl--xl'}
            data-in={animate && ch !== ':' ? '' : undefined}
          >
            {ch}
          </span>
        ))}
      </span>
      <span className="sr-only">
        {t('board.next.sr', { defaultValue: 'Next run at 11:00 or 23:00 UTC' })}
        {text ? `: ${text.slice(0, 2)} hours ${text.slice(3)} minutes` : ''}
      </span>
    </p>
  );
}

/** A count as big flap tiles (at least three, so 7 reads 007 on the board). */
export function BigCount({ value }: { value: number }) {
  const s = String(Math.max(0, Math.round(value)));
  return (
    <span className="lxb-count" dir="ltr" aria-hidden>
      {s.padStart(3, '0').split('').map((ch, i) => (
        <span key={i} className="lxb-fl lxb-fl--xl" data-dim={i < 3 - s.length ? '' : undefined}>
          {ch}
        </span>
      ))}
    </span>
  );
}
