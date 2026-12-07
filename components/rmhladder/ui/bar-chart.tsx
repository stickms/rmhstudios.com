import { useLocaleFormat } from '@/hooks/useLocaleFormat';

/**
 * Flat bars drawn as engraved hatched columns, with a label under the first and last. Negative values hang below a
 * zero rule, so a sign is never told by colour. The bars are `aria-hidden`: a hidden summary and table carry the
 * numbers. The component owns no strings: `summary` and `columns` arrive translated.
 */
export function BarChart({
  bars,
  label,
  summary,
  columns,
  format,
}: {
  bars: { label: string; value: number }[];
  label: string;
  summary: string;
  columns: { label: string; value: string };
  format?: (n: number) => string;
}) {
  const { number } = useLocaleFormat();
  const show = format ?? ((n: number) => number(n));
  const max = Math.max(0, ...bars.map((b) => b.value));
  const min = Math.min(0, ...bars.map((b) => b.value));
  const span = max - min || 1;
  const zero = (max / span) * 100;
  const first = bars[0];
  const last = bars[bars.length - 1];

  return (
    <figure className="lx-bars">
      <figcaption className="sr-only">{summary}</figcaption>
      <div aria-hidden className="lx-bars__plot">
        {bars.map((bar) => (
          <div key={bar.label} className="lx-bars__slot">
            <div
              className="lx-bars__bar"
              data-sign={bar.value < 0 ? 'neg' : 'pos'}
              style={{
                height: `${(Math.abs(bar.value) / span) * 100}%`,
                minHeight: bar.value === 0 ? 0 : 2,
                ...(bar.value >= 0 ? { bottom: `${100 - zero}%` } : { top: `${zero}%` }),
              }}
            />
          </div>
        ))}
        <div className="lx-bars__zero" style={{ top: `${zero}%` }} />
      </div>
      {first && last ? (
        <div aria-hidden className="lx-bars__ends">
          <span>{first.label}</span>
          <span>{last.label}</span>
        </div>
      ) : null}
      <div className="sr-only">
        <table>
          <caption>{label}</caption>
          <thead>
            <tr>
              <th scope="col">{columns.label}</th>
              <th scope="col">{columns.value}</th>
            </tr>
          </thead>
          <tbody>
            {bars.map((bar) => (
              <tr key={bar.label}>
                <th scope="row">{bar.label}</th>
                <td>{show(bar.value)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </figure>
  );
}
