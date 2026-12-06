import { Button } from '@/components/ui/button';

interface ProgressRowProps {
  label: string;
  percent: number;
  cancelLabel: string;
  onCancel: () => void;
  testId?: string;
}

/** A labelled progress bar with a Cancel button; the label and percent are announced politely. */
export function ProgressRow({ label, percent, cancelLabel, onCancel, testId }: ProgressRowProps) {
  const value = Math.max(0, Math.min(100, Math.round(percent)));
  return (
    <div className="flex flex-col gap-2" aria-live="polite" data-testid={testId}>
      <div className="flex items-center justify-between gap-3 text-sm text-site-text-muted">
        <span>{label}</span>
        <span className="tabular-nums">{value}%</span>
      </div>
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={value}
        aria-label={label}
        className="surface-field h-2.5 overflow-hidden rounded-full"
      >
        <div className="h-full rounded-full bg-site-accent" style={{ width: `${value}%` }} />
      </div>
      <div>
        <Button size="sm" onClick={onCancel} data-testid="mjify-cancel">
          {cancelLabel}
        </Button>
      </div>
    </div>
  );
}
