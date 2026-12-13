/**
 * The Ledger, composed from the page kit (kit.tsx) as a product page in the keynote scheme. A launch line on paper, then
 * the register on the stage: every simulation run is one line, and each line carries the hash of the line above it. The
 * reader can edit a cell of an early line; the page recomputes that line's SHA-256 and every later one with Web Crypto,
 * marks the lines that no longer match (a cross, the word, the old hash struck), and leaves the lines above untouched.
 * Then how to read a line (five tiles), the four guarantees, what the Ledger does not do (a ruled list on the stage),
 * what a re-run reports (three tiles), and the close.
 *
 * Server HTML is complete: the eight hashes are real and precomputed (lib/adaptive-intelligence/ledger.ts). Still path:
 * no flash on a recomputed line; the cross and the word say the same thing.
 */
import { useEffect, useId, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Chevron, Cta, Hero, SectionHead, Tile, Tiles } from '../kit';
import { LEDGER_HASHES, LEDGER_ROWS, chainHashes } from '@/lib/adaptive-intelligence/ledger';
import type { LedgerRow } from '@/lib/adaptive-intelligence/ledger';
import './ledger.css';

type Cell = 'run' | 'model' | 'params' | 'outputs';
const CELLS: readonly Cell[] = ['run', 'model', 'params', 'outputs'];

const short = (h: string) => h.slice(0, 16);

export default function LedgerPage() {
  const { t } = useTranslation('c-rmhtech');
  const [editing, setEditing] = useState(false);
  const [rows, setRows] = useState<LedgerRow[]>(() => LEDGER_ROWS.map((r) => ({ ...r })));
  const [hashes, setHashes] = useState<string[]>(() => [...LEDGER_HASHES]);
  const token = useRef(0);
  const noteId = useId();

  // Recompute the chain after an edit: one pass, latest edit wins.
  const edit = (i: number, cell: Cell, value: string) => {
    const next = rows.map((r, k) => (k === i ? { ...r, [cell]: value } : r));
    setRows(next);
    const mine = ++token.current;
    void chainHashes(next).then((h) => {
      if (mine === token.current) setHashes(h);
    });
  };
  const reset = () => {
    token.current++;
    setRows(LEDGER_ROWS.map((r) => ({ ...r })));
    setHashes([...LEDGER_HASHES]);
  };
  useEffect(() => () => void token.current++, []);

  const changed = rows.map((r, i) => CELLS.some((c) => r[c] !== LEDGER_ROWS[i]![c]));
  const altered = hashes.map((h, i) => h !== LEDGER_HASHES[i]);
  const first = altered.indexOf(true);
  const nAltered = altered.filter(Boolean).length;
  const status =
    first < 0
      ? t('ledger.status.ok', { defaultValue: 'Every line matches its recorded hash.' })
      : t('ledger.status.broken', {
          defaultValue:
            'Line {{first}} was edited. {{n}} of {{total}} hashes no longer match; the {{above}} lines above it are unchanged.',
          first: first + 1,
          n: nAltered,
          total: rows.length,
          above: first,
        });

  const heads: Record<Cell | 'no' | 'hash', string> = {
    no: t('ledger.col.no', { defaultValue: 'No.' }),
    run: t('ledger.col.run', { defaultValue: 'Run' }),
    model: t('ledger.col.model', { defaultValue: 'Model' }),
    params: t('ledger.col.params', { defaultValue: 'Parameters' }),
    outputs: t('ledger.col.outputs', { defaultValue: 'Outputs' }),
    hash: t('ledger.col.hash', { defaultValue: 'Hash of this line and the one above' }),
  };

  const anatomy = [
    {
      mark: 'a',
      title: t('ledger.anatomy.inputs.title', { defaultValue: 'The model, by what it contains' }),
      body: t('ledger.anatomy.inputs.body', {
        defaultValue:
          'The network definition (every neuron, every connection) is named by the SHA-256 of its bytes, not by a file name. Two networks with the same name and different wiring can never be confused, and the same network under two names is stored once.',
      }),
    },
    {
      mark: 'b',
      title: t('ledger.anatomy.env.title', { defaultValue: 'The environment and the hardware' }),
      body: t('ledger.anatomy.env.body', {
        defaultValue:
          'The simulator image by digest, the code by commit, and the hardware the run used: processor, number of ranks, floating-point precision. A tag such as “latest” can be moved; a digest cannot, and the same code on a different machine can give different bits.',
      }),
    },
    {
      mark: 'c',
      title: t('ledger.anatomy.params.title', { defaultValue: 'Parameters, integrator, step and seed' }),
      body: t('ledger.anatomy.params.body', {
        defaultValue:
          'Every parameter, including defaults nobody typed, the integrator, the time step and the random seeds. A simulation that will not reproduce usually differs in a value somebody did not know they had chosen.',
      }),
    },
    {
      mark: 'd',
      title: t('ledger.anatomy.outputs.title', { defaultValue: 'Outputs, hashed as they are written' }),
      body: t('ledger.anatomy.outputs.body', {
        defaultValue:
          'Spike trains and state are hashed as they are written, with the wall-clock time and the memory the run used.',
      }),
    },
    {
      mark: 'e',
      title: t('ledger.anatomy.chain.title', { defaultValue: 'A chain, so edits show' }),
      body: t('ledger.anatomy.chain.body', {
        defaultValue:
          'An entry’s identifier is the hash of its body and of the entry before it. Altering any past entry changes every identifier after it, so an edit after the fact is visible to anyone holding a later one.',
      }),
    },
  ];
  const guarantees = [
    {
      mark: '1',
      title: t('ledger.g.addressed.title', { defaultValue: 'Content-addressed' }),
      body: t('ledger.g.addressed.body', {
        defaultValue:
          'Networks and outputs are found by what they are, so a moved or renamed file is still the same file.',
      }),
    },
    {
      mark: '2',
      title: t('ledger.g.pinned.title', { defaultValue: 'Pinned' }),
      body: t('ledger.g.pinned.body', {
        defaultValue:
          'Software and hardware are recorded by digest and description, never by a name that can be re-pointed.',
      }),
    },
    {
      mark: '3',
      title: t('ledger.g.chained.title', { defaultValue: 'Chained' }),
      body: t('ledger.g.chained.body', {
        defaultValue: 'Entries are append-only and hash-linked, so the history cannot be rewritten quietly.',
      }),
    },
    {
      mark: '4',
      title: t('ledger.g.rerunnable.title', { defaultValue: 'Re-runnable' }),
      body: t('ledger.g.rerunnable.body', {
        defaultValue:
          'Any entry can be executed again and its outputs compared, hash by hash, with the ones it recorded, or statistic by statistic where bit-exactness is not possible.',
      }),
    },
  ];
  const limits = [
    {
      mark: '†',
      title: t('ledger.limits.wrong.title', { defaultValue: 'It does not make a wrong model right.' }),
      body: t('ledger.limits.wrong.body', {
        defaultValue: 'It makes a wrong model checkable, which is how wrong models get found.',
      }),
    },
    {
      mark: '‡',
      title: t('ledger.limits.nondet.title', { defaultValue: 'It does not hide nondeterminism.' }),
      body: t('ledger.limits.nondet.body', {
        defaultValue:
          'Parallel floating-point sums depend on the order of addition, so the same run on a different number of ranks can give different bits. Such runs declare that they are reproducible in statistics, not bytes, and a re-run is judged against the statistics they name.',
      }),
    },
    {
      mark: '§',
      title: t('ledger.limits.chaos.title', { defaultValue: 'It cannot make chaos repeatable.' }),
      body: t('ledger.limits.chaos.body', {
        defaultValue:
          'Spiking networks are sensitive to tiny differences: a one-bit change can move individual spikes while leaving rates and irregularity the same. The Ledger records which of the two a re-run reproduced.',
      }),
    },
    {
      mark: '¶',
      title: t('ledger.limits.licence.title', { defaultValue: 'It does not copy what it may not.' }),
      body: t('ledger.limits.licence.body', {
        defaultValue:
          'Connectome data are recorded by checksum, version and source. Where a licence forbids copying, the Ledger records where it came from instead of storing it.',
      }),
    },
  ];
  const outcomes = [
    {
      id: 'bytes',
      title: t('ledger.rerun.bytes.title', { defaultValue: 'Same bytes' }),
      body: t('ledger.rerun.bytes.body', {
        defaultValue:
          'Same image, same hardware class, same seed: every output hash matches. This is the strongest result and the usual one for single-threaded runs.',
      }),
    },
    {
      id: 'stats',
      title: t('ledger.rerun.stats.title', { defaultValue: 'Same statistics' }),
      body: t('ledger.rerun.stats.body', {
        defaultValue:
          'Bits differ, but the statistics named in the entry (rates, irregularity, correlations) agree within the stated tolerance. The re-run says which.',
      }),
    },
    {
      id: 'moved',
      title: t('ledger.rerun.moved.title', { defaultValue: 'A step that moved' }),
      body: t('ledger.rerun.moved.body', {
        defaultValue:
          'A difference is traced to the first entry in the chain whose output changed, and reported with the size of the change.',
      }),
    },
  ];

  return (
    <AiPage id="ledger" ground="paper">
      <Band ground="paper" width="wide" className="lg-open" labelledBy="ai-h1">
        <Hero
          eyebrow={t('ledger.eyebrow', { defaultValue: 'Append-only record' })}
          title={t('ledger.hero.title', { defaultValue: 'The Ledger' })}
          turn={t('ledger.hero.turn', { defaultValue: 'Every run, chained.' })}
          lede={t('ledger.hero.line', {
            defaultValue:
              'An append-only record of every simulation run: model version, parameters, seed, integrator, hardware and the hash of every output. Every figure points back to the entry that made it.',
          })}
          actions={
            <>
              <a href="#lg-register" className="ai-btn">
                {t('ledger.hero.try', { defaultValue: 'Break the chain' })}
              </a>
              <Link
                to="/adaptive-intelligence/simulations/$simulation"
                params={{ simulation: 'brunel-2000' }}
                className="ai-more"
              >
                {t('ledger.hero.run', { defaultValue: 'See a recorded run' })}
                <Chevron />
              </Link>
            </>
          }
        />
      </Band>

      <Band ground="screen" width="wide" id="lg-register" className="lg-register" labelledBy="lg-reg-h">
        <SectionHead
          id="lg-reg-h"
          align="center"
          eyebrow={t('ledger.reg.eyebrow', { defaultValue: 'The register' })}
          title={t('ledger.reg.title', { defaultValue: 'Eight runs, eight hashes' })}
          lede={
            <span id={noteId}>
              {t('ledger.try', {
                defaultValue:
                  'Try it. Edit a value in an early line and watch every hash below it stop matching. The lines are illustrative; the hashes are real SHA-256 of the text shown.',
              })}
            </span>
          }
        />
        <div className="lg-bar" data-rise="">
          <div className="lg-buttons">
            {/* ui-handrolled-ok: a toggle drawn as the scheme's blue pill (.ai-btn); the kit's Button follows the site theme */}
            <button type="button" className="ai-btn lg-btn" aria-pressed={editing} onClick={() => setEditing((e) => !e)}>
              {editing
                ? t('ledger.edit.off', { defaultValue: 'Stop editing' })
                : t('ledger.edit.on', { defaultValue: 'Edit a value' })}
            </button>
            {/* ui-handrolled-ok: the scheme's outline pill (.ai-btn--ghost); the kit's Button follows the site theme */}
            <button
              type="button"
              className="ai-btn ai-btn--ghost lg-btn"
              onClick={reset}
              disabled={first < 0 && !changed.some(Boolean)}
            >
              {t('ledger.reset', { defaultValue: 'Reset' })}
            </button>
          </div>
          <p className="lg-status" role="status" aria-live="polite" data-broken={first >= 0 ? '' : undefined}>
            <span className="lg-status-mark" aria-hidden="true">
              {first < 0 ? '✓' : '✕'}
            </span>
            {status}
          </p>
        </div>

        <div className="lg-scroll" data-rise="">
          <table className="lg-reg" aria-describedby={noteId}>
            <caption className="ai-sr">
              {t('ledger.reg.caption', {
                defaultValue: 'Register of eight runs. Each line carries the hash of the line above it.',
              })}
            </caption>
            <thead>
              <tr>
                <th scope="col" className="lg-c-no">
                  {heads.no}
                </th>
                {CELLS.map((c) => (
                  <th scope="col" key={c} className={`lg-c-${c}`}>
                    {heads[c]}
                  </th>
                ))}
                <th scope="col" className="lg-c-hash">
                  {heads.hash}
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r, i) => {
                const state = changed[i] ? 'edited' : altered[i] ? 'altered' : 'ok';
                return (
                  <tr key={r.no} className="lg-row" data-state={state}>
                    <th scope="row" className="lg-c-no" data-label={heads.no}>
                      <span className="lg-knot" aria-hidden="true" />
                      {r.no}
                    </th>
                    {CELLS.map((c) => (
                      <td key={c} className={`lg-c-${c}`} data-label={heads[c]}>
                        {editing ? (
                          // ui-handrolled-ok: a cell of the register made editable in place, in the register's mono
                          <input
                            className="lg-in"
                            type="text"
                            value={r[c]}
                            spellCheck={false}
                            autoComplete="off"
                            aria-label={`${heads[c]}, ${heads.no} ${r.no}`}
                            onChange={(e) => edit(i, c, e.target.value)}
                          />
                        ) : (
                          r[c]
                        )}
                      </td>
                    ))}
                    <td className="lg-c-hash" data-label={heads.hash}>
                      {altered[i] ? (
                        <>
                          <s className="lg-old">{short(LEDGER_HASHES[i]!)}</s>
                          <span key={hashes[i]} className="lg-new">
                            {short(hashes[i]!)}
                          </span>
                          <span className="lg-flag">
                            <span aria-hidden="true">✕ </span>
                            {changed[i]
                              ? t('ledger.st.edited', { defaultValue: 'edited' })
                              : t('ledger.st.altered', { defaultValue: 'altered' })}
                          </span>
                        </>
                      ) : (
                        <>
                          <span className="lg-hash">{short(hashes[i]!)}</span>
                          <span className="lg-flag lg-flag--ok">
                            <span aria-hidden="true">✓ </span>
                            {t('ledger.st.ok', { defaultValue: 'matches' })}
                          </span>
                        </>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </Band>

      <Band ground="paper" width="wide" className="lg-anatomy" labelledBy="lg-read-h">
        <SectionHead id="lg-read-h" title={t('ledger.group.read', { defaultValue: 'How to read a line' })} />
        <Tiles>
          {anatomy.map((n, i) => (
            <Tile key={n.mark} span={i < 3 ? 4 : 6} eyebrow={n.mark} title={n.title} body={<p>{n.body}</p>} />
          ))}
        </Tiles>
      </Band>

      <Band ground="sheet" width="wide" className="lg-guarantees" labelledBy="lg-g-h">
        <SectionHead id="lg-g-h" align="center" title={t('ledger.g.title', { defaultValue: 'Four guarantees' })} />
        <ol className="ai-tiles">
          {guarantees.map((g) => (
            <Tile
              key={g.mark}
              as="li"
              span={3}
              title={g.title}
              body={<p>{g.body}</p>}
              mediaFirst
              media={
                <span className="lg-g-n" aria-hidden="true">
                  {g.mark}
                </span>
              }
            />
          ))}
        </ol>
      </Band>

      <Band ground="screen" width="wide" className="lg-limits" labelledBy="lg-limits-h">
        <SectionHead
          id="lg-limits-h"
          title={t('ledger.limits.title', { defaultValue: 'What the Ledger does not do' })}
        />
        <ul className="lg-limit-list">
          {limits.map((l) => (
            <li key={l.mark} className="lg-limit" data-rise="">
              <span className="lg-mark" aria-hidden="true">
                {l.mark}
              </span>
              <div>
                <h3 className="lg-limit-title">{l.title}</h3>
                <p className="lg-limit-body">{l.body}</p>
              </div>
            </li>
          ))}
        </ul>
      </Band>

      <Band ground="paper" width="wide" className="lg-rerun" labelledBy="lg-rerun-h">
        <SectionHead
          id="lg-rerun-h"
          title={t('ledger.rerun.title', { defaultValue: 'What a re-run reports' })}
          lede={t('ledger.rerun.lede', {
            defaultValue: 'Three outcomes, never a bare pass or fail. Which one you get is part of the record.',
          })}
        />
        <ol className="ai-tiles">
          {outcomes.map((o, i) => (
            <Tile
              key={o.id}
              as="li"
              span={4}
              tone={i === 0 ? 'stage' : undefined}
              eyebrow={String(i + 1).padStart(2, '0')}
              title={o.title}
              body={<p>{o.body}</p>}
            />
          ))}
        </ol>
      </Band>

      <Band ground="sheet" width="base" className="lg-close" labelledBy="lg-close-h">
        <Cta
          id="lg-close-h"
          title={t('ledger.close.claim', { defaultValue: 'Recorded is not the same as right.' })}
          turn={t('ledger.close.check', { defaultValue: 'It is how right gets checked.' })}
          actions={
            <>
              <Link to="/adaptive-intelligence/contact" className="ai-btn">
                {t('request-access', { defaultValue: 'Request access' })}
              </Link>
              <Link to="/adaptive-intelligence/method" className="ai-more">
                {t('ledger.close.method', { defaultValue: 'What “matches” means' })}
                <Chevron />
              </Link>
            </>
          }
        />
      </Band>
    </AiPage>
  );
}
