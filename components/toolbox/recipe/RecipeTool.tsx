import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField, NumberField } from '@/components/toolbox/fields';
import { ToolFrame } from '@/components/toolbox/ToolFrame';
import { scaleRecipe } from '@/lib/toolbox/recipe';

const SAMPLE = '2 cups flour\n1 1/2 tsp baking powder\n1/2 tsp salt\n3 tbsp sugar\n1 1/4 cups milk\n1 egg\nButter for the pan';

export function RecipeTool() {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState(SAMPLE);
  const [original, setOriginal] = useState('4');
  const [wanted, setWanted] = useState('6');
  const factor = Number(wanted) / Number(original);
  const valid = Number(original) > 0 && Number(wanted) > 0;

  return (
    <ToolFrame slug="recipe">
      <div className="grid gap-4 sm:grid-cols-2">
        <NumberField
          label={t('recipe-original', { defaultValue: 'The recipe serves' })}
          value={original}
          onChange={setOriginal}
          min={0}
          invalid={!(Number(original) > 0)}
        />
        <NumberField
          label={t('recipe-wanted', { defaultValue: 'You want to serve' })}
          value={wanted}
          onChange={setWanted}
          min={0}
          invalid={!(Number(wanted) > 0)}
        />
      </div>
      <AreaField
        label={t('recipe-ingredients', { defaultValue: 'Ingredients, one per line' })}
        value={text}
        onChange={setText}
        rows={9}
        mono={false}
      />
      <AreaField
        label={t('recipe-scaled', { defaultValue: 'Scaled' })}
        value={valid ? scaleRecipe(text, factor) : ''}
        readOnly
        rows={9}
        mono={false}
      />
    </ToolFrame>
  );
}
