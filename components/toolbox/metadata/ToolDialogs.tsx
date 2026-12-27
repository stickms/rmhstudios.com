import { useId, useMemo, useRef, useState, type ReactNode } from 'react';
import { flushSync } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { ToolSwitch } from '@/components/toolbox/ToolFrame';
import { changeCase, parseTitles, replaceText, tidyText, type CaseStyle } from '@/lib/toolbox/metadata/batch';
import { familyFields, fieldInput } from '@/lib/toolbox/metadata/fields';
import { fromFileName, guessPattern, parsePattern, PATTERN_FIELDS, toFileName } from '@/lib/toolbox/metadata/patterns';
import * as S from '@/lib/toolbox/metadata/session';
import type { Family, FieldId, Fields } from '@/lib/toolbox/metadata/types';
import { fieldChoices, fieldLabel } from './copy';
import type { Edit, Metadata } from './use-metadata';

export type Tool = 'titles' | 'from-names' | 'to-names' | 'text';

interface ToolProps {
  group: S.Group;
  targets: readonly string[];
  m: Metadata;
  apply: (edit: Edit) => void;
}

/** The tools that write many tags at once. Each shows what every file would get before anything is changed. */
export function ToolDialog({ tool, title, onClose, ...rest }: Omit<ToolProps, 'apply'> & { tool: Tool; title: string; onClose: () => void }) {
  const { t } = useTranslation('toolbox');
  const names: Record<Tool, string> = {
    titles: t('md-tool-titles', { defaultValue: 'Paste a list of titles' }),
    'from-names': t('md-tool-from-names', { defaultValue: 'Fill in from file names' }),
    'to-names': t('md-tool-to-names', { defaultValue: 'Rename the files' }),
    text: t('md-tool-text', { defaultValue: 'Edit text in many fields' }),
  };
  const props = {
    ...rest,
    apply: (edit: Edit) => {
      rest.m.apply(edit);
      onClose();
    },
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="flex max-h-[85dvh] flex-col gap-4 overflow-y-auto sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{names[tool]}</DialogTitle>
          <DialogDescription>{title}</DialogDescription>
        </DialogHeader>
        {tool === 'titles' && <Titles {...props} />}
        {tool === 'from-names' && <FromNames {...props} />}
        {tool === 'to-names' && <ToNames {...props} />}
        {tool === 'text' && <EditText {...props} />}
      </DialogContent>
    </Dialog>
  );
}

function Apply({ disabled, onClick, children }: { disabled: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <DialogFooter>
      <Button variant="primary" disabled={disabled} onClick={onClick}>
        {children}
      </Button>
    </DialogFooter>
  );
}

/** What each file has now, and what it would get. */
function Outcome({ rows }: { rows: readonly { id: string; from: string; to: ReactNode }[] }) {
  const { t } = useTranslation('toolbox');
  if (!rows.length) return null;
  return (
    <div className="flex min-h-0 flex-col gap-2">
      <h3 className="t-label">{t('md-preview', { defaultValue: 'Preview' })}</h3>
      <ul className="max-h-64 overflow-y-auto">
        {rows.map((r) => (
          <li key={r.id} className="rule-row grid grid-cols-2 gap-4 py-2">
            <span className="min-w-0 break-words text-sm text-site-text-muted" dir="auto">
              {r.from}
            </span>
            <span className="t-body min-w-0 break-words" dir="auto">
              {r.to}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

function Titles({ targets, m, apply }: ToolProps) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const [text, setText] = useState('');
  const titles = parseTitles(text);
  const rows = targets.slice(0, titles.length).map((x, i) => ({ id: x, from: m.doc.drafts[x]?.tags.fields.title || m.files.get(x)!.name, to: titles[i] }));
  return (
    <>
      <div className="flex flex-col gap-2">
        <Label htmlFor={id}>{t('md-titles-label', { defaultValue: 'One title on each line, in list order' })}</Label>
        <Textarea id={id} rows={8} value={text} onChange={(e) => setText(e.target.value)} spellCheck={false} />
        <p className="text-sm text-site-text-muted" role="status">
          {titles.length && titles.length !== targets.length
            ? t('md-titles-mismatch', { defaultValue: '{{titles}} titles for {{files}} files', titles: titles.length, files: targets.length })
            : t('md-titles-hint', { defaultValue: 'Track numbers and lengths are left out when every line has them.' })}
        </p>
      </div>
      <Outcome rows={rows} />
      <Apply disabled={!titles.length} onClick={() => apply((d, all) => S.applyFields(d, all, Object.fromEntries(rows.map((r) => [r.id, { title: r.to }]))))}>
        {t('md-set-titles', { defaultValue: 'Set the titles' })}
      </Apply>
    </>
  );
}

/** A pattern field, with its fields as buttons that write themselves in where the caret is. */
function PatternField({ value, onChange, fields, family, valid }: { value: string; onChange: (v: string) => void; fields: readonly FieldId[]; family: Family; valid: boolean }) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const insert = (field: FieldId) => {
    const el = input.current;
    const [from, to] = [el?.selectionStart ?? value.length, el?.selectionEnd ?? value.length];
    const token = `{${field}}`;
    // The new text has to be in the field before the caret can go after it.
    flushSync(() => onChange(value.slice(0, from) + token + value.slice(to)));
    el?.focus();
    el?.setSelectionRange(from + token.length, from + token.length);
  };
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{t('md-pattern', { defaultValue: 'Pattern' })}</Label>
      <Input ref={input} id={id} value={value} onChange={(e) => onChange(e.target.value)} dir="ltr" spellCheck={false} autoComplete="off" className="font-mono" aria-invalid={valid ? undefined : true} />
      <div className="flex flex-wrap gap-2">
        {fields.map((f) => (
          <Button key={f} size="xs" onClick={() => insert(f)}>
            {fieldLabel(t, f, family)}
          </Button>
        ))}
      </div>
      {!valid && <p className="text-sm text-site-danger">{t('md-pattern-bad', { defaultValue: 'A name in braces is not a field.' })}</p>}
    </div>
  );
}

function usePatternFields(m: Metadata, targets: readonly string[]) {
  return useMemo(() => {
    const supported = S.supportedBy(m.files, targets);
    return { supported, fields: PATTERN_FIELDS.filter((f) => supported.has(f)) };
  }, [m.files, targets]);
}

function FromNames({ group, targets, m, apply }: ToolProps) {
  const { t } = useTranslation('toolbox');
  const { supported, fields } = usePatternFields(m, targets);
  const [pattern, setPattern] = useState(() => guessPattern(targets.map((id) => m.files.get(id)!.name), supported));
  const valid = parsePattern(pattern) !== null;
  const found = targets.map((id) => [id, fromFileName(m.files.get(id)!.name, pattern)] as const);
  const fits = found.filter((x): x is readonly [string, Fields] => x[1] !== null);
  return (
    <>
      <PatternField value={pattern} onChange={setPattern} fields={fields} family={group.family} valid={valid} />
      <Outcome
        rows={found.map(([id, f]) => ({
          id,
          from: m.files.get(id)!.name,
          to: f
            ? Object.entries(f)
                .map(([k, v]) => `${fieldLabel(t, k as FieldId, group.family)}: ${v}`)
                .join('\n')
                .split('\n')
                .map((line, i) => (
                  <span key={i} className="block">
                    {line}
                  </span>
                ))
            : t('md-pattern-no-fit', { defaultValue: 'Does not fit' }),
        }))}
      />
      <Apply disabled={!fits.length} onClick={() => apply((d, all) => S.applyFields(d, all, Object.fromEntries(fits)))}>
        {t('md-fill-in', { count: fits.length, defaultValue_one: 'Fill in {{count}} file', defaultValue_other: 'Fill in {{count}} files' })}
      </Apply>
    </>
  );
}

const DEFAULT_NAMES: Record<Family, string> = {
  audio: '{track} {title}', video: '{show} S{season}E{episode} {title}', image: '{title}', book: '{artist} - {title}', comic: '{series} {seriesIndex} {title}', document: '{title}',
};

function ToNames({ group, targets, m, apply }: ToolProps) {
  const { t } = useTranslation('toolbox');
  const { fields } = usePatternFields(m, targets);
  const [pattern, setPattern] = useState(m.settings.names[group.family] ?? DEFAULT_NAMES[group.family]);
  const valid = parsePattern(pattern) !== null;
  const named = targets.map((id) => ({ id, from: m.files.get(id)!.name, to: valid ? toFileName(m.files.get(id)!.name, pattern, m.doc.drafts[id]!.tags.fields) : null }));
  const ready = named.filter((n) => n.to !== null);
  return (
    <>
      <PatternField value={pattern} onChange={setPattern} fields={fields} family={group.family} valid={valid} />
      <p className="text-sm text-site-text-muted">{t('md-names-hint', { defaultValue: 'A slash makes a folder in the ZIP. Files saved in place keep their names.' })}</p>
      <Outcome rows={named.map((n) => ({ ...n, to: n.to ?? t('md-names-empty', { defaultValue: 'Nothing to name it with' }) }))} />
      <Apply
        disabled={!ready.length}
        onClick={() => {
          m.setSettings({ names: { ...m.settings.names, [group.family]: pattern } });
          apply((d, all) => ready.reduce((next, n) => S.setName(next, all.get(n.id)!, n.to), d));
        }}
      >
        {t('md-rename', { count: ready.length, defaultValue_one: 'Rename {{count}} file', defaultValue_other: 'Rename {{count}} files' })}
      </Apply>
    </>
  );
}

type TextAction = 'replace' | 'case' | 'tidy';

function EditText({ group, targets, m, apply }: ToolProps) {
  const { t } = useTranslation('toolbox');
  const ids = { what: useId(), where: useId(), find: useId(), replace: useId(), style: useId() };
  const fields = useMemo(() => {
    const { main, more } = familyFields(group.family, S.supportedBy(m.files, targets));
    return [...main, ...more].filter((f) => ['text', 'long', 'list', 'genre'].includes(fieldInput(f)) && !fieldChoices(t, f));
  }, [group.family, m.files, targets, t]);
  const [where, setWhere] = useState<FieldId | 'all'>('title');
  const [action, setAction] = useState<TextAction>('replace');
  const [find, setFind] = useState('');
  const [replace, setReplace] = useState('');
  const [matchCase, setMatchCase] = useState(false);
  const [style, setStyle] = useState<CaseStyle>('title');

  const chosen = where === 'all' ? fields : [where];
  const change = (text: string) => (action === 'replace' ? replaceText(text, find, replace, matchCase) : action === 'case' ? changeCase(text, style) : tidyText(text));
  const rows = targets.flatMap((id) =>
    chosen.flatMap((f) => {
      const from = m.doc.drafts[id]?.tags.fields[f];
      if (!from) return [];
      const to = change(from);
      return to === from ? [] : [{ id: `${id}:${f}`, from: where === 'all' ? `${fieldLabel(t, f, group.family)}: ${from}` : from, to: to || t('md-empty', { defaultValue: 'Empty' }) }];
    }),
  );
  return (
    <>
      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-2">
          <Label htmlFor={ids.what}>{t('md-text-what', { defaultValue: 'Change' })}</Label>
          <Select id={ids.what} value={action} onChange={(e) => setAction(e.target.value as TextAction)}>
            <option value="replace">{t('md-text-replace', { defaultValue: 'Find and replace' })}</option>
            <option value="case">{t('md-text-case', { defaultValue: 'Capital letters' })}</option>
            <option value="tidy">{t('md-text-tidy', { defaultValue: 'Extra spaces and underscores' })}</option>
          </Select>
        </div>
        <div className="flex flex-col gap-2">
          <Label htmlFor={ids.where}>{t('md-text-where', { defaultValue: 'In' })}</Label>
          <Select id={ids.where} value={where} onChange={(e) => setWhere(e.target.value as FieldId | 'all')}>
            <option value="all">{t('md-text-all', { defaultValue: 'All text fields' })}</option>
            {fields.map((f) => (
              <option key={f} value={f}>
                {fieldLabel(t, f, group.family)}
              </option>
            ))}
          </Select>
        </div>
        {action === 'replace' && (
          <>
            <div className="flex flex-col gap-2">
              <Label htmlFor={ids.find}>{t('md-text-find', { defaultValue: 'Find' })}</Label>
              <Input id={ids.find} value={find} dir="auto" autoComplete="off" onChange={(e) => setFind(e.target.value)} />
            </div>
            <div className="flex flex-col gap-2">
              <Label htmlFor={ids.replace}>{t('md-text-with', { defaultValue: 'Replace with' })}</Label>
              <Input id={ids.replace} value={replace} dir="auto" autoComplete="off" onChange={(e) => setReplace(e.target.value)} />
            </div>
          </>
        )}
        {action === 'case' && (
          <div className="flex flex-col gap-2">
            <Label htmlFor={ids.style}>{t('md-case', { defaultValue: 'Write it as' })}</Label>
            <Select id={ids.style} value={style} onChange={(e) => setStyle(e.target.value as CaseStyle)}>
              <option value="title">{t('md-case-title', { defaultValue: 'Title of a Song' })}</option>
              <option value="sentence">{t('md-case-sentence', { defaultValue: 'Title of a song' })}</option>
              <option value="upper">{t('md-case-upper', { defaultValue: 'TITLE OF A SONG' })}</option>
              <option value="lower">{t('md-case-lower', { defaultValue: 'title of a song' })}</option>
            </Select>
          </div>
        )}
      </div>
      {action === 'replace' && <ToolSwitch label={t('md-match-case', { defaultValue: 'Match capital letters' })} checked={matchCase} onCheckedChange={setMatchCase} />}
      <Outcome rows={rows} />
      <Apply disabled={!rows.length} onClick={() => apply((d, all) => S.mapText(d, all, targets, chosen, change))}>
        {rows.length
          ? t('md-text-apply', { count: rows.length, defaultValue_one: 'Change {{count}} field', defaultValue_other: 'Change {{count}} fields' })
          : t('md-text-none', { defaultValue: 'Nothing to change' })}
      </Apply>
    </>
  );
}
