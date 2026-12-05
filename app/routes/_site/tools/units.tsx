import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { UnitsTool } from '@/components/toolbox/units/UnitsTool';

export const Route = createFileRoute('/_site/tools/units')({
  head: definePage({
    path: '/tools/units',
    title: "Unit Converter | RMH Studios",
    description:
      "Convert length, mass, volume and cooking measures, temperature, speed, area, data size and time. Type in either box and the other follows.",
  }),
  component: UnitsTool,
});
