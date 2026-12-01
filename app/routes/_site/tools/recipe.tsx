import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { RecipeTool } from '@/components/toolbox/recipe/RecipeTool';

export const Route = createFileRoute('/_site/tools/recipe')({
  head: definePage({
    path: '/tools/recipe',
    title: "Recipe Scaler | RMH Studios",
    description:
      "Scale a recipe up or down for a different number of servings, with quantities written as cooking fractions.",
  }),
  component: RecipeTool,
});
