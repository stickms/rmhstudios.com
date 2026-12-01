import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { TripTool } from '@/components/toolbox/trip/TripTool';

export const Route = createFileRoute('/_site/tools/trip')({
  head: definePage({
    path: '/tools/trip',
    title: "Trip Fuel Cost Calculator | RMH Studios",
    description:
      "Work out the fuel and cost of a drive from distance, fuel economy and price, in miles or kilometres, split between people.",
  }),
  component: TripTool,
});
