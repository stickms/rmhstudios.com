import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { HealthTool } from '@/components/toolbox/health/HealthTool';

export const Route = createFileRoute('/_site/tools/health')({
  head: definePage({
    path: '/tools/health',
    title: "BMI and Daily Calorie Calculator | RMH Studios",
    description:
      "Body mass index with the healthy range for your height, plus an estimate of daily calories for your activity level.",
  }),
  component: HealthTool,
});
