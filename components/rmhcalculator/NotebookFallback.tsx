/**
 * The notebook while its chunk loads: the sheet in the Notebook's own frame (styles/notebook.css), with the header's
 * controls at their sizes and the body's three columns at the editor's twelve-line height, so the panel is not blank
 * when the tab is chosen and the notebook lands in the space it fills. No registration marks: the sheet that arrives
 * draws them.
 */
import { Skeleton } from '@/components/ui/skeleton';
import { Paper } from '@/components/rmhcalculator/Paper';

export function NotebookFallback() {
  return (
    <Paper as="section" aria-hidden="true" className="rmhcalc-nb" data-fallback="">
      <div className="rmhcalc-nb__head">
        <Skeleton className="rmhcalc-nb__pick h-10" />
        <div className="rmhcalc-nb__name">
          <Skeleton className="rmhcalc-nb__title h-10" />
        </div>
        <div className="rmhcalc-nb__actions">
          <Skeleton className="h-9 w-20 pointer-coarse:h-11" />
          <Skeleton className="h-9 w-20 pointer-coarse:h-11" />
        </div>
      </div>
      <div className="rmhcalc-nb__body" dir="ltr">
        <div className="rmhcalc-nb__gutter" />
        <div className="rmhcalc-nb__editor">
          <div className="rmhcalc-nb__lines">
            <Skeleton className="h-3.5 w-1/2" />
            <Skeleton className="h-3.5 w-2/5" />
            <Skeleton className="h-3.5 w-1/3" />
          </div>
        </div>
        <div className="rmhcalc-nb__results" />
      </div>
      <div className="rmhcalc-nb__status">
        <Skeleton className="h-3.5 w-3/5" />
      </div>
    </Paper>
  );
}
