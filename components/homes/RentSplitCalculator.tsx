import { Plus, Trash2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { CopyButton } from '@/components/ui/copy-button';
import { Input } from '@/components/ui/input';
import { Slider } from '@/components/ui/slider';
import { FEATURE_WEIGHTS } from '@/lib/homes/rent-split';
import { MAX_ROOMS, type RentSplitState } from '@/lib/homes/rent-split-url';
import { FEATURES, money, useSplitModel } from '@/components/homes/split/useSplitModel';

/**
 * Fair rent split (F10): rent = a shared part split evenly + a private part
 * split by room points (area × feature multipliers). Every number shows its
 * derivation, and the cents always add up to the rent. The state round-trips
 * through the URL (`onChange` + `shareUrl`), so no database is involved.
 */
export function RentSplitCalculator({
  initial,
  onChange,
  className,
}: {
  initial: RentSplitState;
  onChange?: (state: RentSplitState) => void;
  className?: string;
}) {
  const { t, rent, setRent, shared, setShared, rooms, setRooms, patch, valid, totalCents, details, sharedTotal, privateTotal, totalPoints, sum, featureLabel, shareUrl } =
    useSplitModel(initial, onChange);

  return (
    <div className={className}>
      <div className="grid gap-4 sm:grid-cols-2">
        <label className="space-y-2 text-sm">
          <span className="text-site-text-muted">
            {t('rs-rent', {
              defaultValue: 'Total monthly rent ($)',
            })}
          </span>
          <Input
            type="number"
            inputMode="decimal"
            min={1}
            max={100000}
            step="any"
            value={rent}
            onChange={(e) => setRent(e.target.value)}
          />
        </label>
        <div className="space-y-2 text-sm">
          <span id="rs-shared-label" className="text-site-text-muted">
            {t('rs-shared', {
              defaultValue: 'Shared part, split evenly: {{pct}}%',
              pct: shared,
            })}
          </span>
          <Slider
            aria-labelledby="rs-shared-label"
            min={0}
            max={90}
            step={5}
            value={[shared]}
            onValueChange={([v]) => setShared(v ?? 0)}
          />
          <p className="text-xs text-site-text-muted">
            {t('rs-shared-hint', {
              defaultValue: 'Kitchen, living room, the address: everyone gets the same of these.',
            })}
          </p>
        </div>
      </div>

      <ul className="mt-4">
        {rooms.map((room, i) => {
          const d = details[i];
          const factors = room.features.map((f) => `× ${FEATURE_WEIGHTS[f]} ${featureLabel[f].toLowerCase()}`);
          return (
            <li key={i} className="rule-row py-5">
              <div className="flex flex-wrap items-end gap-3">
                <label className="min-w-32 flex-1 space-y-2 text-sm">
                  <span className="text-site-text-muted">
                    {t('rs-room-name', {
                      defaultValue: 'Room name',
                    })}
                  </span>
                  <Input
                    value={room.name}
                    maxLength={24}
                    onChange={(e) =>
                      patch(i, {
                        name: e.target.value,
                      })
                    }
                  />
                </label>
                <label className="w-28 space-y-2 text-sm">
                  <span className="text-site-text-muted">
                    {t('rs-area', {
                      defaultValue: 'Area (m² or ft²)',
                    })}
                  </span>
                  <Input
                    type="number"
                    inputMode="decimal"
                    min={1}
                    max={10000}
                    step="any"
                    value={room.area}
                    onChange={(e) =>
                      patch(i, {
                        area: Math.max(1, Number(e.target.value) || 1),
                      })
                    }
                  />
                </label>
                {rooms.length > 2 && (
                  <IconButton
                    type="button"
                    icon={Trash2}
                    label={t('rs-remove', {
                      defaultValue: 'Remove room',
                    })}
                    onClick={() => setRooms((cur) => cur.filter((_, j) => j !== i))}
                  />
                )}
              </div>
              <div
                className="mt-3 flex flex-wrap gap-2"
                role="group"
                aria-label={t('rs-features', {
                  defaultValue: 'Room features',
                })}
              >
                {FEATURES.map((f) => {
                  const on = room.features.includes(f);
                  return (
                    <Button
                      key={f}
                      type="button"
                      size="sm"
                      variant={on ? 'default' : 'default'}
                      aria-pressed={on}
                      className="min-h-11"
                      onClick={() =>
                        patch(i, {
                          features: on ? room.features.filter((x) => x !== f) : [...room.features, f],
                        })
                      }
                    >
                      {featureLabel[f]}
                    </Button>
                  );
                })}
              </div>
              {d && (
                <div className="mt-3 border-t border-site-border pt-3 text-sm">
                  <p className="text-lg font-semibold text-site-text">
                    {t('rs-pays', {
                      defaultValue: '{{name}} pays {{amount}} / month',
                      name: room.name || `#${i + 1}`,
                      amount: money(d.cents),
                    })}
                  </p>
                  <ul className="mt-1 space-y-1 text-site-text-muted">
                    <li>
                      {t('rs-d-points', {
                        defaultValue: 'Points: {{area}} area {{factors}} = {{points}}',
                        area: room.area,
                        factors: factors.join(' '),
                        points: d.points.toFixed(1),
                      })}
                    </li>
                    <li>
                      {t('rs-d-shared', {
                        defaultValue: 'Shared part: {{total}} ({{pct}}% of the rent) ÷ {{rooms}} rooms = {{amount}}',
                        total: money(sharedTotal),
                        pct: shared,
                        rooms: rooms.length,
                        amount: money(d.sharedCents),
                      })}
                    </li>
                    <li>
                      {t('rs-d-private', {
                        defaultValue: 'Private part: {{total}} × {{points}} ÷ {{all}} points = {{amount}}',
                        total: money(privateTotal),
                        points: d.points.toFixed(1),
                        all: totalPoints.toFixed(1),
                        amount: money(d.privateCents),
                      })}
                    </li>
                  </ul>
                </div>
              )}
            </li>
          );
        })}
      </ul>

      <div className="mt-4 flex flex-wrap items-center gap-3">
        {rooms.length < MAX_ROOMS && (
          <Button
            type="button"
            size="sm"
            variant="default"
            className="min-h-11"
            onClick={() =>
              setRooms((cur) => [
                ...cur,
                {
                  name: `Room ${cur.length + 1}`,
                  area: 120,
                  features: [],
                },
              ])
            }
          >
            <Plus aria-hidden />
            {t('rs-add', {
              defaultValue: 'Add a room',
            })}
          </Button>
        )}
        <CopyButton
          value={shareUrl}
          label={t('rs-copy', {
            defaultValue: 'Copy share link',
          })}
          toastOnCopy
        >
          {t('rs-copy', {
            defaultValue: 'Copy share link',
          })}
        </CopyButton>
      </div>
      {valid && (
        <p className="mt-3 text-xs text-site-text-muted">
          {t('rs-check', {
            defaultValue: 'Amounts are rounded to whole cents so the rooms add up to exactly {{total}} (sum: {{sum}}).',
            total: money(totalCents),
            sum: money(sum),
          })}
        </p>
      )}
    </div>
  );
}
