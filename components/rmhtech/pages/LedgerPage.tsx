/**
 * The Ledger: a bound account book. Every simulation run is one line in a ruled register, and each line carries the
 * hash of the line above it. The reader can edit a cell of an early line; the page recomputes that line's SHA-256 and
 * every later one with Web Crypto, marks the lines that no longer match (a cross, the word, the old hash struck), and
 * leaves the lines above untouched. The anatomy of an entry, the four guarantees, what the Ledger does not do and what
 * a re-run reports are written as footnote rows under the register.
 *
 * Server HTML is complete: the eight hashes are real and precomputed (lib/adaptive-intelligence/ledger.ts). Still path:
 * no flash on a recomputed line; the cross and the word say the same thing.
 */
import { useEffect, useId, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { SpikeRule } from '../SpikeRule';
import { useReveal } from '../motion/useReveal';
import { LEDGER_HASHES, LEDGER_ROWS, chainHashes } from '@/lib/adaptive-intelligence/ledger';
import type { LedgerRow } from '@/lib/adaptive-intelligence/ledger';
import './ledger.css';

type Cell = 'run' | 'model' | 'params' | 'outputs';
const CELLS: readonly Cell[] = ['run', 'model', 'params', 'outputs'];

const short = (h: string) => h.slice(0, 16);

export default function LedgerPage() {
  const { t } = useTranslation('c-rmhtech');
  const root = useRef<HTMLDivElement>(null);
  useReveal(root);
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

  const note = (mark: string, title: string, body: string) => (
    <tr key={mark} className="lg-note">
      <th scope="row" className="lg-mark">
        {mark}
      </th>
      <td colSpan={5}>
        <strong>{title}</strong> {body}
      </td>
    </tr>
  );

  return (
    <AiPage id="ledger" ground="paper">
      <div ref={root} className="lg">
        <header className="lg-head">
          <p className="lg-kicker">{t('ledger.kicker', { defaultValue: 'Account book of runs · append only' })}</p>
          <div>
            <h1 className="lg-title">{t('ledger.hero.title', { defaultValue: 'The Ledger' })}</h1>
            <SpikeRule />
          </div>
          <p className="lg-lede">
            {t('ledger.hero.line', {
              defaultValue:
                'An append-only record of every simulation run: model version, parameters, seed, integrator, hardware and the hash of every output. Every figure points back to the entry that made it.',
            })}
          </p>
        </header>

        <div className="lg-bar">
          <p className="lg-try" id={noteId}>
            {t('ledger.try', {
              defaultValue:
                'Try it. Edit a value in an early line and watch every hash below it stop matching. The lines are illustrative; the hashes are real SHA-256 of the text shown.',
            })}
          </p>
          <div className="lg-buttons">
            <button type="button" className="lg-btn" aria-pressed={editing} onClick={() => setEditing((e) => !e)}>
              {editing
                ? t('ledger.edit.off', { defaultValue: 'Stop editing' })
                : t('ledger.edit.on', { defaultValue: 'Edit a value' })}
            </button>
            <button type="button" className="lg-btn" onClick={reset} disabled={first < 0 && !changed.some(Boolean)}>
              {t('ledger.reset', { defaultValue: 'Reset' })}
            </button>
          </div>
        </div>
        <p className="lg-status" role="status" aria-live="polite" data-broken={first >= 0 ? '' : undefined}>
          <span className="lg-status-mark" aria-hidden="true">
            {first < 0 ? '✓' : '✕'}
          </span>
          {status}
        </p>

        <div className="lg-scroll">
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
            <tbody className="lg-notes">
              <tr>
                <th scope="colgroup" colSpan={6} className="lg-group">
                  {t('ledger.group.read', { defaultValue: 'How to read a line' })}
                </th>
              </tr>
              {note(
                'a',
                t('ledger.anatomy.inputs.title', { defaultValue: 'The model, by what it contains' }),
                t('ledger.anatomy.inputs.body', {
                  defaultValue:
                    'The network definition (every neuron, every connection) is named by the SHA-256 of its bytes, not by a file name. Two networks with the same name and different wiring can never be confused, and the same network under two names is stored once.',
                }),
              )}
              {note(
                'b',
                t('ledger.anatomy.env.title', { defaultValue: 'The environment and the hardware' }),
                t('ledger.anatomy.env.body', {
                  defaultValue:
                    'The simulator image by digest, the code by commit, and the hardware the run used: processor, number of ranks, floating-point precision. A tag such as “latest” can be moved; a digest cannot, and the same code on a different machine can give different bits.',
                }),
              )}
              {note(
                'c',
                t('ledger.anatomy.params.title', { defaultValue: 'Parameters, integrator, step and seed' }),
                t('ledger.anatomy.params.body', {
                  defaultValue:
                    'Every parameter, including defaults nobody typed, the integrator, the time step and the random seeds. A simulation that will not reproduce usually differs in a value somebody did not know they had chosen.',
                }),
              )}
              {note(
                'd',
                t('ledger.anatomy.outputs.title', { defaultValue: 'Outputs, hashed as they are written' }),
                t('ledger.anatomy.outputs.body', {
                  defaultValue:
                    'Spike trains and state are hashed as they are written, with the wall-clock time and the memory the run used.',
                }),
              )}
              {note(
                'e',
                t('ledger.anatomy.chain.title', { defaultValue: 'A chain, so edits show' }),
                t('ledger.anatomy.chain.body', {
                  defaultValue:
                    'An entry’s identifier is the hash of its body and of the entry before it. Altering any past entry changes every identifier after it, so an edit after the fact is visible to anyone holding a later one.',
                }),
              )}
            </tbody>
            <tbody className="lg-notes">
              <tr>
                <th scope="colgroup" colSpan={6} className="lg-group">
                  {t('ledger.g.title', { defaultValue: 'Four guarantees' })}
                </th>
              </tr>
              {note(
                '1',
                t('ledger.g.addressed.title', { defaultValue: 'Content-addressed' }),
                t('ledger.g.addressed.body', {
                  defaultValue:
                    'Networks and outputs are found by what they are, so a moved or renamed file is still the same file.',
                }),
              )}
              {note(
                '2',
                t('ledger.g.pinned.title', { defaultValue: 'Pinned' }),
                t('ledger.g.pinned.body', {
                  defaultValue:
                    'Software and hardware are recorded by digest and description, never by a name that can be re-pointed.',
                }),
              )}
              {note(
                '3',
                t('ledger.g.chained.title', { defaultValue: 'Chained' }),
                t('ledger.g.chained.body', {
                  defaultValue: 'Entries are append-only and hash-linked, so the history cannot be rewritten quietly.',
                }),
              )}
              {note(
                '4',
                t('ledger.g.rerunnable.title', { defaultValue: 'Re-runnable' }),
                t('ledger.g.rerunnable.body', {
                  defaultValue:
                    'Any entry can be executed again and its outputs compared, hash by hash, with the ones it recorded, or statistic by statistic where bit-exactness is not possible.',
                }),
              )}
            </tbody>
            <tbody className="lg-notes">
              <tr>
                <th scope="colgroup" colSpan={6} className="lg-group">
                  {t('ledger.limits.title', { defaultValue: 'What the Ledger does not do' })}
                </th>
              </tr>
              {note(
                '†',
                t('ledger.limits.wrong.title', { defaultValue: 'It does not make a wrong model right.' }),
                t('ledger.limits.wrong.body', {
                  defaultValue: 'It makes a wrong model checkable, which is how wrong models get found.',
                }),
              )}
              {note(
                '‡',
                t('ledger.limits.nondet.title', { defaultValue: 'It does not hide nondeterminism.' }),
                t('ledger.limits.nondet.body', {
                  defaultValue:
                    'Parallel floating-point sums depend on the order of addition, so the same run on a different number of ranks can give different bits. Such runs declare that they are reproducible in statistics, not bytes, and a re-run is judged against the statistics they name.',
                }),
              )}
              {note(
                '§',
                t('ledger.limits.chaos.title', { defaultValue: 'It cannot make chaos repeatable.' }),
                t('ledger.limits.chaos.body', {
                  defaultValue:
                    'Spiking networks are sensitive to tiny differences: a one-bit change can move individual spikes while leaving rates and irregularity the same. The Ledger records which of the two a re-run reproduced.',
                }),
              )}
              {note(
                '¶',
                t('ledger.limits.licence.title', { defaultValue: 'It does not copy what it may not.' }),
                t('ledger.limits.licence.body', {
                  defaultValue:
                    'Connectome data are recorded by checksum, version and source. Where a licence forbids copying, the Ledger records where it came from instead of storing it.',
                }),
              )}
            </tbody>
          </table>
        </div>

        <section className="lg-rerun" aria-labelledby="lg-rerun-h">
          <h2 className="lg-h2" id="lg-rerun-h">
            {t('ledger.rerun.title', { defaultValue: 'What a re-run reports' })}
          </h2>
          <p className="lg-sub">
            {t('ledger.rerun.lede', {
              defaultValue: 'Three outcomes, never a bare pass or fail. Which one you get is part of the record.',
            })}
          </p>
          <table className="lg-reg lg-reg--small">
            <caption className="ai-sr">{t('ledger.rerun.title', { defaultValue: 'What a re-run reports' })}</caption>
            <thead>
              <tr>
                <th scope="col">{t('ledger.rerun.col.outcome', { defaultValue: 'Outcome' })}</th>
                <th scope="col">{t('ledger.rerun.col.means', { defaultValue: 'What it means' })}</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <th scope="row" data-label={t('ledger.rerun.col.outcome', { defaultValue: 'Outcome' })}>
                  {t('ledger.rerun.bytes.title', { defaultValue: 'Same bytes' })}
                </th>
                <td data-label={t('ledger.rerun.col.means', { defaultValue: 'What it means' })}>
                  {t('ledger.rerun.bytes.body', {
                    defaultValue:
                      'Same image, same hardware class, same seed: every output hash matches. This is the strongest result and the usual one for single-threaded runs.',
                  })}
                </td>
              </tr>
              <tr>
                <th scope="row" data-label={t('ledger.rerun.col.outcome', { defaultValue: 'Outcome' })}>
                  {t('ledger.rerun.stats.title', { defaultValue: 'Same statistics' })}
                </th>
                <td data-label={t('ledger.rerun.col.means', { defaultValue: 'What it means' })}>
                  {t('ledger.rerun.stats.body', {
                    defaultValue:
                      'Bits differ, but the statistics named in the entry (rates, irregularity, correlations) agree within the stated tolerance. The re-run says which.',
                  })}
                </td>
              </tr>
              <tr>
                <th scope="row" data-label={t('ledger.rerun.col.outcome', { defaultValue: 'Outcome' })}>
                  {t('ledger.rerun.moved.title', { defaultValue: 'A step that moved' })}
                </th>
                <td data-label={t('ledger.rerun.col.means', { defaultValue: 'What it means' })}>
                  {t('ledger.rerun.moved.body', {
                    defaultValue:
                      'A difference is traced to the first entry in the chain whose output changed, and reported with the size of the change.',
                  })}
                </td>
              </tr>
            </tbody>
          </table>
        </section>

        <footer className="lg-foot">
          <p className="lg-close">
            {t('ledger.close.line', {
              defaultValue: 'Recorded is not the same as right. It is how right gets checked.',
            })}
          </p>
          <nav className="lg-links" aria-label={t('ledger.links', { defaultValue: 'Next' })}>
            <Link to="/adaptive-intelligence/simulations/$simulation" params={{ simulation: 'brunel-2000' }}>
              {t('ledger.hero.run', { defaultValue: 'See a recorded run' })}
            </Link>
            <Link to="/adaptive-intelligence/method">
              {t('ledger.close.method', { defaultValue: 'What “matches” means' })}
            </Link>
            <Link to="/adaptive-intelligence/contact">{t('request-access', { defaultValue: 'Request access' })}</Link>
          </nav>
        </footer>
      </div>
    </AiPage>
  );
}
