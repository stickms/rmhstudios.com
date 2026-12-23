import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { FieldError, ToolFrame } from '@/components/toolbox/ToolFrame';
import { Tabs } from '@/components/ui/tabs';
import { BingoMake } from './BingoMake';
import { BingoPlay } from './BingoPlay';
import { useBingo, type BingoView } from './use-bingo';

export function BingoTool() {
  const { t } = useTranslation('toolbox');
  const bingo = useBingo();
  const idBase = useId();
  return (
    <ToolFrame slug="bingo">
      <Tabs
        idBase={idBase}
        value={bingo.view}
        onChange={(id) => bingo.setView(id as BingoView)}
        aria-label={t('bingo-view', { defaultValue: 'Bingo' })}
        tabs={[
          { id: 'make', label: t('bingo-view-make', { defaultValue: 'Make cards' }) },
          { id: 'play', label: t('bingo-view-play', { defaultValue: 'Play and call' }) },
        ]}
      />
      <div
        role="tabpanel"
        id={`${idBase}-panel-${bingo.view}`}
        aria-labelledby={`${idBase}-tab-${bingo.view}`}
        className="flex flex-col gap-9"
      >
        {bingo.view === 'make' ? (
          <BingoMake
            bingo={bingo}
            notice={
              bingo.badLink && (
                <FieldError>
                  {bingo.badLink === 'missing'
                    ? t('bingo-link-missing', {
                        defaultValue: 'That set is private or no longer exists. Ask for a new link.',
                      })
                    : t('bingo-link-failed', {
                        defaultValue: 'That set could not be opened. Check your connection and reload the page.',
                      })}
                </FieldError>
              )
            }
          />
        ) : (
          <BingoPlay bingo={bingo} />
        )}
      </div>
    </ToolFrame>
  );
}
