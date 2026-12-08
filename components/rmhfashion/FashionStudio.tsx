/**
 * **RMH Fashion** — a wardrobe built around the person wearing it.
 *
 * The figure is not a mannequin the clothes were modelled onto. It is the other
 * way round: every garment in `lib/fashion/garments.ts` is a description of
 * WHICH PART OF A BODY IT COVERS, and the geometry is that body plus a
 * thickness. Move the height slider and the coat gets longer, because the coat
 * was never anything but the torso and the top of the thighs, plus 46 mm.
 *
 * So this page has three controls and they are all the same control:
 *
 *   the figure   — who is wearing it
 *   the wardrobe — what they have on
 *   the swatches — what colour it is
 *
 * The garment, dye and preset names live in `./labels.ts` (shared with the
 * microsite's look pages), spelled out for the reason given there.
 */

import {
  lazy,
  useCallback,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';
import {
  RotateCcw,
  Shirt,
  Sparkles,
  User,
  X,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Slider } from '@/components/ui/slider';
import { FIGURE_LIMITS } from '@/lib/fashion/figure';
import {
  FIGURE_TONES,
  SWATCHES,
  swatchVar,
  type SwatchId,
} from '@/lib/fashion/palette';
import {
  applyPreset,
  byCategory,
  defaultOutfit,
  dye,
  isWorn,
  layered,
  PRESETS,
  remove,
  setFigure,
  setTone,
  wear,
  type Outfit,
} from '@/lib/fashion/wardrobe';
import './fashion.css';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { useFashionLabels } from './labels';

/**
 * The stage pulls in three.js — around a megabyte of vendor JS — so it is split
 * out and only fetched once somebody opens this tab. The wardrobe below it works
 * without it, which is also what a machine with no WebGL gets.
 */
const FashionStage =
  lazy(
    () =>
      import('./FashionStage').then(
        (
          m,
        ) => ({
          default:
            m.FashionStage,
        }),
      ),
  );


/**
 * `initial` is the outfit the stage opens with: a look from the collections (`?look=` on /rmh-fashion/studio), or
 * the default everyday outfit when it is left out.
 */
export interface StudioMeasure {
  /** The figure's height in whole centimetres. */
  heightCm: number;
  /** The outermost garment's thickness off the skin in millimetres, 0 when nothing is worn. */
  layerMm: number;
  /** The id of that outermost garment, or null. */
  layer: string | null;
  /** How many garments are worn. */
  count: number;
}

/**
 * `onMeasure`, when given, is told the figure's height and its outermost layer whenever either changes. It is read-only:
 * the page around the stage uses it to draw dimension lines, and nothing in the studio depends on it.
 */
export function FashionStudio({ initial, onMeasure }: { initial?: Outfit; onMeasure?: (m: StudioMeasure) => void } = {}) {
  const {
    t,
    garments,
    categories,
    swatches,
    presets,
  } =
    useFashionLabels();
  const [
    outfit,
    setOutfit,
  ] =
    useState<Outfit>(
      () => initial ?? defaultOutfit(),
    );

  const worn =
    useMemo(
      () =>
        layered(
          outfit,
        ),
      [
        outfit,
      ],
    );
  useEffect(() => {
    if (!onMeasure) return;
    const outer = worn[worn.length - 1];
    onMeasure({
      heightCm: Math.round(outfit.figure.height * 100),
      layerMm: outer ? Math.round(outer.garment.offset * 1000) : 0,
      layer: outer ? outer.garment.id : null,
      count: worn.length,
    });
  }, [onMeasure, outfit.figure.height, worn]);

  const rail =
    useMemo(
      () =>
        byCategory(),
      [],
    );

  const describe =
    useCallback(
      (
        o: Outfit,
      ) =>
        t(
          'stage-description',
          {
            defaultValue:
              'A {{height}} cm figure on a turntable, wearing {{outfit}}.',
            height:
              Math.round(
                o
                  .figure
                  .height *
                  100,
              ),
            outfit:
              layered(
                o,
              )
                .length >
              0
                ? layered(
                    o,
                  )
                    .map(
                      (
                        l,
                      ) =>
                        garments[
                          l
                            .garment
                            .id
                        ] ??
                        l
                          .garment
                          .id,
                    )
                    .join(
                      ', ',
                    )
                : t(
                    'nothing',
                    {
                      defaultValue:
                        'nothing yet',
                    },
                  ),
          },
        ),
      [
        t,
        garments,
      ],
    );

  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-col gap-2">
        <p className="max-w-prose text-site-text-muted">
          {t(
            'lede-fit',
            {
              defaultValue:
                'A wardrobe built around the person wearing it. Nothing here has a shape of its own: every garment is the part of the body it covers, plus its own thickness, so change the figure and the clothes change with it. Dress it, dye it, turn it, and poke it to send a wave across the whole outfit.',
            },
          )}
        </p>
      </header>

      <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.05fr)]">
        <section
          aria-label={t(
            'stage-label',
            {
              defaultValue:
                'Figure viewer',
            },
          )}
        >
          <ArrivalSuspense
            fallback={
              <div className="rmhfash-stage rounded-site flex items-center justify-center">
                <p className="px-6 text-center text-xs text-site-text-muted">
                  {t(
                    'loading',
                    {
                      defaultValue:
                        'Preparing the fitting room…',
                    },
                  )}
                </p>
              </div>
            }
          >
            <FashionStage
              outfit={
                outfit
              }
              description={describe(
                outfit,
              )}
            />
          </ArrivalSuspense>
        </section>

        <div className="flex flex-col gap-4">
          {/* ── Looks ───────────────────────────────────────────────────── */}
          <section className="flex flex-col gap-3">
            <SectionHeading
              icon={
                Sparkles
              }
            >
              {t(
                'looks-heading',
                {
                  defaultValue:
                    'Looks',
                },
              )}
            </SectionHeading>
            <div className="flex flex-wrap gap-2">
              {PRESETS.map(
                (
                  preset,
                ) => (
                  <Button
                    key={
                      preset.id
                    }
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                      setOutfit(
                        (
                          o,
                        ) =>
                          applyPreset(
                            o,
                            preset.id,
                          ),
                      )
                    }
                  >
                    {presets[
                      preset
                        .id
                    ] ??
                      preset.id}
                  </Button>
                ),
              )}
              <Button
                variant="ghost"
                size="sm"
                onClick={() =>
                  setOutfit(
                    defaultOutfit(),
                  )
                }
                title={t(
                  'start-over',
                  {
                    defaultValue:
                      'Start over',
                  },
                )}
              >
                <RotateCcw
                  className="size-3.5"
                  aria-hidden
                />
                {t(
                  'start-over',
                  {
                    defaultValue:
                      'Start over',
                  },
                )}
              </Button>
            </div>
          </section>

          {/* ── The figure ──────────────────────────────────────────────── */}
          <section className="flex flex-col gap-4 py-5">
            <SectionHeading
              icon={
                User
              }
            >
              {t(
                'figure-heading',
                {
                  defaultValue:
                    'Your figure',
                },
              )}
            </SectionHeading>

            <FigureSlider
              label={t(
                'figure-height',
                {
                  defaultValue:
                    'Height',
                },
              )}
              value={
                outfit
                  .figure
                  .height
              }
              limits={
                FIGURE_LIMITS.height
              }
              format={(
                v,
              ) =>
                t(
                  'figure-height-value',
                  {
                    defaultValue:
                      '{{cm}} cm',
                    cm: Math.round(
                      v *
                        100,
                    ),
                  },
                )
              }
              onChange={(
                height,
              ) =>
                setOutfit(
                  (
                    o,
                  ) =>
                    setFigure(
                      o,
                      {
                        height,
                      },
                    ),
                )
              }
            />
            <FigureSlider
              label={t(
                'figure-build',
                {
                  defaultValue:
                    'Build',
                },
              )}
              value={
                outfit
                  .figure
                  .build
              }
              limits={
                FIGURE_LIMITS.build
              }
              format={(
                v,
              ) =>
                `${Math.round(v * 100)}%`
              }
              onChange={(
                build,
              ) =>
                setOutfit(
                  (
                    o,
                  ) =>
                    setFigure(
                      o,
                      {
                        build,
                      },
                    ),
                )
              }
            />
            <FigureSlider
              label={t(
                'figure-taper',
                {
                  defaultValue:
                    'Shoulders',
                },
              )}
              value={
                outfit
                  .figure
                  .taper
              }
              limits={
                FIGURE_LIMITS.taper
              }
              format={(
                v,
              ) =>
                `${Math.round(v * 100)}%`
              }
              onChange={(
                taper,
              ) =>
                setOutfit(
                  (
                    o,
                  ) =>
                    setFigure(
                      o,
                      {
                        taper,
                      },
                    ),
                )
              }
            />

            <Swatches
              legend={t(
                'figure-tone',
                {
                  defaultValue:
                    'Tone',
                },
              )}
              options={
                FIGURE_TONES
              }
              value={
                outfit.tone
              }
              names={
                swatches
              }
              onPick={(
                tone,
              ) =>
                setOutfit(
                  (
                    o,
                  ) =>
                    setTone(
                      o,
                      tone,
                    ),
                )
              }
            />
          </section>

          {/* ── Wearing ─────────────────────────────────────────────────── */}
          <section className="flex flex-col gap-3">
            <SectionHeading
              icon={
                Shirt
              }
            >
              {t(
                'wearing-heading',
                {
                  defaultValue:
                    'Wearing',
                },
              )}
              <span className="ml-1 text-site-text-muted">
                (
                {
                  worn.length
                }
                )
              </span>
            </SectionHeading>
            {worn.length ===
            0 ? (
              <p className="text-sm text-site-text-muted">
                {t(
                  'wearing-empty',
                  {
                    defaultValue:
                      'Nothing on. Pick something from the wardrobe below.',
                  },
                )}
              </p>
            ) : (
              <ul className="flex flex-col">
                {worn.map(
                  ({
                    item,
                    garment,
                  }) => (
                    <li
                      key={
                        garment.id
                      }
                      className="rule-row flex flex-col gap-2 py-3"
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-sm font-semibold text-site-text">
                          {garments[
                            garment
                              .id
                          ] ??
                            garment.id}
                        </span>
                        <Button
                          variant="ghost"
                          size="icon-xs"
                          onClick={() =>
                            setOutfit(
                              (
                                o,
                              ) =>
                                remove(
                                  o,
                                  garment.id,
                                ),
                            )
                          }
                          aria-label={t(
                            'take-off',
                            {
                              defaultValue:
                                'Take off {{garment}}',
                              garment:
                                garments[
                                  garment
                                    .id
                                ] ??
                                garment.id,
                            },
                          )}
                        >
                          <X
                            className="size-3"
                            aria-hidden
                          />
                        </Button>
                      </div>
                      <Swatches
                        legend={t(
                          'colour-of',
                          {
                            defaultValue:
                              'Colour of {{garment}}',
                            garment:
                              garments[
                                garment
                                  .id
                              ] ??
                              garment.id,
                          },
                        )}
                        hideLegend
                        options={
                          SWATCHES
                        }
                        value={
                          item.swatch
                        }
                        names={
                          swatches
                        }
                        onPick={(
                          swatch,
                        ) =>
                          setOutfit(
                            (
                              o,
                            ) =>
                              dye(
                                o,
                                garment.id,
                                swatch,
                              ),
                          )
                        }
                      />
                    </li>
                  ),
                )}
              </ul>
            )}
          </section>

          {/* ── The wardrobe ────────────────────────────────────────────── */}
          <section className="flex flex-col gap-4">
            <SectionHeading
              icon={
                Shirt
              }
            >
              {t(
                'wardrobe-heading',
                {
                  defaultValue:
                    'Wardrobe',
                },
              )}
            </SectionHeading>
            {rail.map(
              (
                group,
              ) => (
                <div
                  key={
                    group.category
                  }
                  className="flex flex-col gap-2"
                >
                  <h4 className="text-xs font-medium text-site-text-muted">
                    {
                      categories[
                        group
                          .category
                      ]
                    }
                  </h4>
                  <div
                    role="group"
                    aria-label={
                      categories[
                        group
                          .category
                      ]
                    }
                    className="flex flex-wrap gap-2"
                  >
                    {group.garments.map(
                      (
                        garment,
                      ) => {
                        const on =
                          isWorn(
                            outfit,
                            garment.id,
                          );
                        return (
                          <button
                            key={
                              garment.id
                            }
                            type="button"
                            onClick={() =>
                              setOutfit(
                                (
                                  o,
                                ) =>
                                  wear(
                                    o,
                                    garment.id,
                                  ),
                              )
                            }
                            aria-pressed={
                              on
                            }
                            // Worn is marked twice — an accent tint AND a heavier
                            // outline — so the state does not depend on hue under
                            // the colour-vision modes (§13).
                            className={`min-h-11 rounded-site px-3 py-2 text-xs transition-colors ${
                              on
                                ? 'text-site-accent ring-2 ring-site-accent'
                                : 'text-site-text-muted hover:text-site-text'
                            }`}
                          >
                            {garments[
                              garment
                                .id
                            ] ??
                              garment.id}
                          </button>
                        );
                      },
                    )}
                  </div>
                </div>
              ),
            )}
          </section>
        </div>
      </div>
    </div>
  );
}

function SectionHeading({
  icon: Icon,
  children,
}: {
  icon: typeof Shirt;
  children: ReactNode;
}) {
  return (
    <h3 className="site-section-label flex items-center gap-2">
      <Icon
        className="size-3.5"
        aria-hidden
      />
      {
        children
      }
    </h3>
  );
}

function FigureSlider({
  label,
  value,
  limits,
  format,
  onChange,
}: {
  label: string;
  value: number;
  limits: {
    min: number;
    max: number;
    step: number;
  };
  format: (
    v: number,
  ) => string;
  onChange: (
    v: number,
  ) => void;
}) {
  return (
    <label className="flex flex-col gap-2">
      <span className="flex items-center justify-between text-xs text-site-text-muted">
        {
          label
        }
        <span className="font-semibold text-site-text">
          {format(
            value,
          )}
        </span>
      </span>
      <Slider
        value={[
          value,
        ]}
        min={
          limits.min
        }
        max={
          limits.max
        }
        step={
          limits.step
        }
        onValueChange={([
          v,
        ]) =>
          onChange(
            v,
          )
        }
        aria-label={
          label
        }
      />
    </label>
  );
}

function Swatches({
  legend,
  hideLegend,
  options,
  value,
  names,
  onPick,
}: {
  legend: string;
  hideLegend?: boolean;
  options: readonly SwatchId[];
  value: SwatchId;
  names: Record<
    SwatchId,
    string
  >;
  onPick: (
    id: SwatchId,
  ) => void;
}) {
  return (
    <div
      role="group"
      aria-label={
        legend
      }
      className="flex flex-col gap-2"
    >
      {!hideLegend && (
        <span className="text-xs text-site-text-muted">
          {
            legend
          }
        </span>
      )}
      <div className="flex flex-wrap gap-2">
        {options.map(
          (
            id,
          ) => {
            const on =
              id ===
              value;
            return (
              <button
                key={
                  id
                }
                type="button"
                onClick={() =>
                  onPick(
                    id,
                  )
                }
                aria-pressed={
                  on
                }
                title={
                  names[
                    id
                  ]
                }
                aria-label={
                  names[
                    id
                  ]
                }
                // The chip IS the colour, so selection cannot be a tint — it is a
                // ring, which reads under every colour-vision mode.
                className={`rmhfash-chip hit-slop size-6 rounded-full transition-transform ${
                  on
                    ? 'ring-2 ring-site-accent scale-110'
                    : 'hover:scale-105'
                }`}
                style={{
                  background: `var(${swatchVar(id)})`,
                }}
              />
            );
          },
        )}
      </div>
    </div>
  );
}
