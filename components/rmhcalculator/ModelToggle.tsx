/**
 * ModelToggle: the choice between DeepSeek Reasoner and DeepSeek Chat, a kit `ChoiceGroup`.
 *
 * Reasoner is the accurate default (it streams its working); Chat trades depth for speed. The current model's hint is
 * the group's description (`aria-describedby`); `descriptionClassName` decides whether it is also shown (a phone's top
 * strip has no room, and the tape says the same thing in a sentence). Presentational: the parent owns the value.
 */
import { useTranslation } from 'react-i18next';
import { CALC_MODELS, type CalcModel } from '@/lib/rmhcalculator/types';
import { ChoiceGroup } from '@/components/ui/choice-group';

export function ModelToggle({
  value,
  onChange,
  disabled,
  className,
  descriptionClassName,
}: {
  value: CalcModel;
  onChange: (model: CalcModel) => void;
  disabled?: boolean;
  className?: string;
  descriptionClassName?: string;
}) {
  const { t } = useTranslation('c-rmhcalculator');

  const label = (model: CalcModel) =>
    model === 'reasoner'
      ? t('model-reasoner', {
          defaultValue: 'Reasoner',
        })
      : t('model-chat', {
          defaultValue: 'Chat',
        });

  return (
    <ChoiceGroup
      value={value}
      onChange={onChange}
      disabled={disabled}
      className={className}
      descriptionClassName={descriptionClassName}
      aria-label={t('model-label', {
        defaultValue: 'Calculation model',
      })}
      // Named by the word in its own case: the calculator paints the options in capitals (styles/base.css).
      options={CALC_MODELS.map((model) => ({ value: model, label: label(model), name: label(model) }))}
      description={
        value === 'reasoner'
          ? t('model-reasoner-hint', {
              defaultValue: 'Most accurate. Shows its working.',
            })
          : t('model-chat-hint', {
              defaultValue: 'Faster. Shows no working.',
            })
      }
    />
  );
}
