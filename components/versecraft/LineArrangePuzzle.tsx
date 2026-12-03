import {
  useMemo,
  useCallback,
  useState,
} from 'react';
import { useTranslation } from 'react-i18next';
import { m as motion, Reorder, useDragControls } from 'framer-motion';
import { GripVertical } from 'lucide-react';
import { useGameStore } from '@/lib/versecraft/store';
import { scoreLineArrangePoem } from '@/lib/versecraft/scoring';
import type {
  LineArrangePuzzleData,
  PoemLine,
} from '@/lib/versecraft/types';

/** `items` with the element at `from` moved to `to`. */
function moveItem<T>(items: readonly T[], from: number, to: number): T[] {
  const next = items.slice();
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved as T);
  return next;
}

function SortableLine({
  line,
  index,
  total,
  onMove,
}: {
  line: PoemLine;
  index: number;
  total: number;
  onMove: (
    from: number,
    to: number,
  ) => void;
}) {
  const {
    t,
  } =
    useTranslation(
      'c-versecraft',
    );
  // Only the grip starts a drag, so a swipe anywhere else on the row still scrolls the page; the arrow buttons
  // below are the keyboard and tap path.
  const controls = useDragControls();
  const [isDragging, setIsDragging] = useState(false);

  return (
    // `data-gesture` (globals.css §user-select): the line IS the poem text, so the gesture that arranges the poem must
    // not highlight it or pop the iOS long-press callout over it.
    <Reorder.Item
      as="div"
      value={line.id}
      dragListener={false}
      dragControls={controls}
      onDragStart={() => setIsDragging(true)}
      onDragEnd={() => setIsDragging(false)}
      style={{ position: 'relative', zIndex: isDragging ? 10 : 0 }}
      data-gesture=""
    >
      <motion.div
        className="flex items-center gap-3 px-4 py-3 rounded mb-2 transition"
        style={{
          backgroundColor:
            isDragging
              ? 'rgba(196, 163, 90, 0.2)'
              : 'rgba(42, 34, 53, 0.7)',
          border: `1px solid ${isDragging ? 'rgba(196, 163, 90, 0.5)' : 'rgba(196, 163, 90, 0.15)'}`,
          opacity:
            isDragging
              ? 0.9
              : 1,
          boxShadow:
            isDragging
              ? '0 8px 20px rgba(0,0,0,0.3)'
              : 'none',
        }}
        whileHover={{
          borderColor:
            'rgba(196, 163, 90, 0.3)',
          backgroundColor:
            'rgba(42, 34, 53, 0.85)',
        }}
      >
        {/* Drag handle: the only place a press starts a drag (so the rest of the row scrolls). */}
        <span
          aria-hidden
          className="flex size-11 shrink-0 cursor-grab touch-none items-center justify-center active:cursor-grabbing"
          style={{ color: '#8a7a55' }}
          onPointerDown={(e) => controls.start(e)}
        >
          <GripVertical size={18} />
        </span>
        <span
          className="text-sm"
          style={{
            color:
              '#555',
          }}
        >
          {index +
            1}
          .
        </span>

        {/* Line indicators */}
        <div className="flex gap-1">
          {line.strongOpener && (
            <span
              className="text-xs px-1.5 py-0.5 rounded"
              style={{
                backgroundColor:
                  'rgba(92, 184, 92, 0.2)',
                color:
                  '#5cb85c',
              }}
            >
              {t(
                'opener',
                {
                  defaultValue:
                    'opener',
                },
              )}
            </span>
          )}
          {line.strongCloser && (
            <span
              className="text-xs px-1.5 py-0.5 rounded"
              style={{
                backgroundColor:
                  'rgba(196, 163, 90, 0.2)',
                color:
                  '#c4a35a',
              }}
            >
              {t(
                'closer',
                {
                  defaultValue:
                    'closer',
                },
              )}
            </span>
          )}
        </div>

        {/* Line text */}
        <p
          className="flex-1 text-sm md:text-base italic"
          style={{
            fontFamily:
              'var(--font-playfair, serif)',
            color:
              '#e8e0d0',
          }}
        >
          {
            line.text
          }
        </p>

        {/* Tap-to-move fallback: drag is awkward on small touch screens */}
        <div className="flex flex-col">
          <button
            type="button"
            aria-label={t(
              'move-line-up',
              {
                defaultValue:
                  'Move line up',
              },
            )}
            disabled={
              index ===
              0
            }
            onClick={() =>
              onMove(
                index,
                index -
                  1,
              )
            }
            className="flex size-11 items-center justify-center text-base disabled:opacity-25"
            style={{
              color:
                '#c4a35a',
              touchAction:
                'manipulation',
            }}
          >
            ▲
          </button>
          <button
            type="button"
            aria-label={t(
              'move-line-down',
              {
                defaultValue:
                  'Move line down',
              },
            )}
            disabled={
              index ===
              total -
                1
            }
            onClick={() =>
              onMove(
                index,
                index +
                  1,
              )
            }
            className="flex size-11 items-center justify-center text-base disabled:opacity-25"
            style={{
              color:
                '#c4a35a',
              touchAction:
                'manipulation',
            }}
          >
            ▼
          </button>
        </div>
      </motion.div>
    </Reorder.Item>
  );
}

export function LineArrangePuzzle() {
  const {
    t,
  } =
    useTranslation(
      'c-versecraft',
    );
  const {
    currentPuzzle,
    arrangedLineIds,
    setArrangedLineIds,
    submitPoem,
  } =
    useGameStore();

  const puzzle =
    currentPuzzle as LineArrangePuzzleData | null;

  const arrangedLines =
    useMemo(() => {
      if (
        !puzzle
      )
        return [];
      return arrangedLineIds
        .map(
          (
            id,
          ) =>
            puzzle.lines.find(
              (
                l,
              ) =>
                l.id ===
                id,
            ),
        )
        .filter(
          (
            l,
          ): l is PoemLine =>
            l !==
            undefined,
        );
    }, [
      puzzle,
      arrangedLineIds,
    ]);

  const poemText =
    useMemo(
      () =>
        arrangedLines
          .map(
            (
              l,
            ) =>
              l.text,
          )
          .join(
            '\n',
          ),
      [
        arrangedLines,
      ],
    );

  const handleMove =
    useCallback(
      (
        from: number,
        to: number,
      ) => {
        if (
          to <
            0 ||
          to >=
            arrangedLineIds.length
        )
          return;
        setArrangedLineIds(
          moveItem(
            arrangedLineIds,
            from,
            to,
          ),
        );
      },
      [
        arrangedLineIds,
        setArrangedLineIds,
      ],
    );

  const handleSubmit =
    useCallback(() => {
      if (
        !puzzle
      )
        return;
      const score =
        scoreLineArrangePoem(
          arrangedLines,
          {
            optimalOrders:
              puzzle.optimalOrders,
            scoringMode:
              puzzle.scoringMode,
          },
        );
      const wordIds =
        arrangedLines.map(
          (
            l,
          ) =>
            l.id,
        );
      submitPoem(
        score,
        wordIds,
        poemText,
        'line_arrange',
      );
    }, [
      puzzle,
      arrangedLines,
      poemText,
      submitPoem,
    ]);

  if (
    !puzzle
  ) {
    return (
      <div className="flex items-center justify-center app-ground">
        <p
          style={{
            color:
              '#a89888',
          }}
        >
          {t(
            'no-puzzle-loaded',
            {
              defaultValue:
                'No puzzle loaded.',
            },
          )}
        </p>
      </div>
    );
  }

  return (
    <div className="flex flex-col app-ground">
      {/* Header */}
      <div
        className="p-4 md:p-6 text-center"
        style={{
          backgroundColor:
            'rgba(26, 21, 32, 0.9)',
        }}
      >
        <h2
          className="text-xl md:text-2xl mb-2"
          style={{
            fontFamily:
              'var(--font-cinzel, serif)',
            color:
              '#c4a35a',
          }}
        >
          {t(
            'arrange-the-lines',
            {
              defaultValue:
                'Arrange the Lines',
            },
          )}
        </h2>
        <p
          className="text-sm md:text-base"
          style={{
            color:
              '#a89888',
          }}
        >
          {puzzle.promptText ||
            t(
              'drag-drop-lines-prompt',
              {
                defaultValue:
                  'Drag and drop the lines to create the best poem.',
              },
            )}
        </p>
      </div>

      {/* Sortable lines */}
      <div
        className="flex-1 p-4 md:p-6"
        data-jelly-zone="playfield"
      >
        <div className="max-w-2xl mx-auto">
          <Reorder.Group
            as="div"
            axis="y"
            values={arrangedLineIds}
            onReorder={setArrangedLineIds}
          >
            {arrangedLines.map((line, i) => (
              <SortableLine
                key={line.id}
                line={line}
                index={i}
                total={arrangedLines.length}
                onMove={handleMove}
              />
            ))}
          </Reorder.Group>
        </div>
      </div>

      {/* Submit area */}
      <div
        className="p-4 md:p-6"
        style={{
          backgroundColor:
            'rgba(26, 21, 32, 0.95)',
          borderTop:
            '1px solid rgba(196, 163, 90, 0.2)',
        }}
      >
        <div className="max-w-2xl mx-auto flex justify-end">
          <button
            onClick={
              handleSubmit
            }
            className="min-h-11 px-8 py-2.5 rounded text-base font-semibold transition-colors"
            style={{
              backgroundColor:
                'rgba(196, 163, 90, 0.3)',
              border:
                '1px solid rgba(196, 163, 90, 0.6)',
              color:
                '#c4a35a',
            }}
          >
            {t(
              'submit-arrangement',
              {
                defaultValue:
                  'Submit Arrangement',
              },
            )}
          </button>
        </div>
      </div>
    </div>
  );
}
