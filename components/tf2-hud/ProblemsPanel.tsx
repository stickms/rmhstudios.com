/**
 * Problems — validation results for the changed files (or the whole HUD on request).
 */

import { AlertTriangle, CircleAlert, Info, Sparkles } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { problemContext } from '@/lib/tf2-hud/ai-context';
import { useEditor } from '@/lib/tf2-hud/store';
import type { Severity } from '@/lib/tf2-hud/validate';
import { cn } from '@/lib/utils';
import { EmptyNote, IconBtn, PanelHead, Toggle } from './ui';
import { useValidationContext } from './validation-context';

const ICON = { error: CircleAlert, warning: AlertTriangle, info: Info } as const;
const TONE: Record<Severity, string> = {
  error: 'text-app-danger',
  warning: 'text-app-warning',
  info: 'text-app-info',
};

export default function ProblemsPanel() {
  const { t } = useTranslation('c-tf2-hud');
  const { issues, counts, scopeAll, setScopeAll, loading, unread } = useValidationContext();
  const jump = useEditor((s) => s.jump);
  const askAssistant = useEditor((s) => s.askAssistant);
  const [showInfo, setShowInfo] = useState(false);
  const list = issues.filter((i) => showInfo || i.severity !== 'info');

  return (
    <div className="flex h-full min-h-0 flex-col">
      <PanelHead
        title={t('problems', { defaultValue: 'Problems' })}
        actions={
          <span className="text-[11px] text-app-text-muted">
            {counts.error} · {counts.warning} · {counts.info}
          </span>
        }
      />
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 border-b border-app-border px-3 py-2 text-xs text-app-text-muted">
        <label className="flex items-center gap-2">
          <Toggle
            label={t('check-all', { defaultValue: 'Check every file' })}
            checked={scopeAll}
            onChange={setScopeAll}
          />
          {t('check-all', { defaultValue: 'Check every file' })}
        </label>
        <label className="flex items-center gap-2">
          <Toggle
            label={t('show-info', { defaultValue: 'Show texture notes' })}
            checked={showInfo}
            onChange={setShowInfo}
          />
          {t('show-info', { defaultValue: 'Show texture notes' })}
        </label>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {unread && !loading ? (
          <p role="status" className="border-b border-app-border px-3 py-2 text-xs text-app-warning">
            {t('files-unread', {
              defaultValue_one: '{{count}} file could not be loaded and was not checked.',
              defaultValue_other: '{{count}} files could not be loaded and were not checked.',
              count: unread,
            })}
          </p>
        ) : null}
        {loading && list.length === 0 ? (
          <EmptyNote>{t('loading', { defaultValue: 'Loading…' })}</EmptyNote>
        ) : list.length === 0 ? (
          !unread && (
          <EmptyNote>
            {scopeAll
              ? t('all-clear-all', { defaultValue: 'No problems found in any file.' })
              : t('all-clear', { defaultValue: 'No problems in your changed files.' })}
          </EmptyNote>
          )
        ) : (
          <ul>
            {list.map((i) => {
              const Icon = ICON[i.severity];
              return (
                <li key={i.id} className="flex items-start">
                  <button
                    type="button"
                    onClick={() => jump(i.path, i.offset ?? 0)}
                    className="flex min-w-0 flex-1 items-start gap-2 px-3 py-2 text-start hover:bg-app-surface-hover"
                  >
                    <Icon className={cn('mt-0.5 size-4 shrink-0', TONE[i.severity])} aria-hidden />
                    <span className="min-w-0">
                      <span className="block text-xs text-app-text">{i.message}</span>
                      <span className="block truncate font-mono text-[11px] text-app-text-dim">
                        {i.path}
                        {i.line ? `:${i.line}` : ''}
                      </span>
                    </span>
                  </button>
                  {/\.res$/i.test(i.path) && i.severity !== 'info' ? (
                    <IconBtn
                      icon={Sparkles}
                      size="xs"
                      className="mt-1.5 me-1"
                      label={t('fix-with-ai', { defaultValue: 'Fix this with the assistant' })}
                      onClick={() =>
                        askAssistant({
                          context: problemContext(i),
                          prompt: t('fix-with-ai-prompt', {
                            defaultValue: 'Fix this problem: {{problem}}',
                            problem: i.message.slice(0, 200),
                          }),
                          autoSend: true,
                        })
                      }
                    />
                  ) : null}
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </div>
  );
}
