import { useDeferredValue, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { Sparkles } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { FieldError, ResultRow, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { AI_TIMEOUT_MS, api } from '@/lib/contract/client';
import {
  MAX_MATCHES,
  REGEX_FLAGS,
  compileRegex,
  findMatches,
  replacePreview,
  segmentText,
  type RegexFlag,
} from '@/lib/toolbox/regex';
import {
  BLOCKS,
  RECIPES,
  exportPattern,
  insertAt,
  needsUnicodeFlag,
  suggestFromExamples,
  type RegexBlock,
  type RegexRecipe,
} from '@/lib/toolbox/regex-build';
import { REGEX_AI_LIMITS } from '@/lib/toolbox/regex-ai';
import { regexAiApi } from '@/lib/toolbox/regex-ai.contract';
import { explainRegex, type ExplainRow } from '@/lib/toolbox/regex-explain';

/** Matches listed in detail; the highlight shows them all. */
const LIST_LIMIT = 100;

function blockLabel(t: TFunction, id: RegexBlock['id']): string {
  switch (id) {
    case 'digit':
      return t('regex-block-digit', { ns: 'toolbox', defaultValue: 'Digit' });
    case 'letter':
      return t('regex-block-letter', { ns: 'toolbox', defaultValue: 'Letter' });
    case 'word':
      return t('regex-block-word', { ns: 'toolbox', defaultValue: 'Word character' });
    case 'space':
      return t('regex-block-space', { ns: 'toolbox', defaultValue: 'Whitespace' });
    case 'any':
      return t('regex-block-any', { ns: 'toolbox', defaultValue: 'Any character' });
    case 'start':
      return t('regex-block-start', { ns: 'toolbox', defaultValue: 'Start' });
    case 'end':
      return t('regex-block-end', { ns: 'toolbox', defaultValue: 'End' });
    case 'word-boundary':
      return t('regex-block-word-boundary', { ns: 'toolbox', defaultValue: 'Word edge' });
    case 'set':
      return t('regex-block-set', { ns: 'toolbox', defaultValue: 'Choice of characters' });
    case 'group':
      return t('regex-block-group', { ns: 'toolbox', defaultValue: 'Group' });
    case 'named-group':
      return t('regex-block-named-group', { ns: 'toolbox', defaultValue: 'Named group' });
    case 'or':
      return t('regex-block-or', { ns: 'toolbox', defaultValue: 'Or' });
    case 'optional':
      return t('regex-block-optional', { ns: 'toolbox', defaultValue: 'Optional' });
    case 'one-or-more':
      return t('regex-block-one-or-more', { ns: 'toolbox', defaultValue: 'One or more' });
    case 'zero-or-more':
      return t('regex-block-zero-or-more', { ns: 'toolbox', defaultValue: 'Any number' });
  }
}

function recipeLabel(t: TFunction, id: RegexRecipe['id']): string {
  switch (id) {
    case 'email':
      return t('regex-recipe-email', { ns: 'toolbox', defaultValue: 'Email address' });
    case 'url':
      return t('regex-recipe-url', { ns: 'toolbox', defaultValue: 'Web address' });
    case 'ipv4':
      return t('regex-recipe-ipv4', { ns: 'toolbox', defaultValue: 'IPv4 address' });
    case 'date':
      return t('regex-recipe-date', { ns: 'toolbox', defaultValue: 'Date (YYYY-MM-DD)' });
    case 'time':
      return t('regex-recipe-time', { ns: 'toolbox', defaultValue: '24-hour time' });
    case 'hex-color':
      return t('regex-recipe-hex-color', { ns: 'toolbox', defaultValue: 'Hex colour' });
    case 'phone':
      return t('regex-recipe-phone', { ns: 'toolbox', defaultValue: 'Phone number' });
    case 'uuid':
      return t('regex-recipe-uuid', { ns: 'toolbox', defaultValue: 'UUID' });
    case 'hashtag':
      return t('regex-recipe-hashtag', { ns: 'toolbox', defaultValue: 'Hashtag' });
    case 'number':
      return t('regex-recipe-number', { ns: 'toolbox', defaultValue: 'Number' });
    case 'duplicate-words':
      return t('regex-recipe-duplicate-words', { ns: 'toolbox', defaultValue: 'Repeated words' });
    case 'trim':
      return t('regex-recipe-trim', { ns: 'toolbox', defaultValue: 'Leading and trailing spaces' });
  }
}

/** One sentence for one row of the outline. */
function explainText(t: TFunction, row: ExplainRow): string {
  const lazy = row.lazy ? t('regex-x-lazy', { ns: 'toolbox', defaultValue: ', as few as possible' }) : '';
  switch (row.kind) {
    case 'literal':
      return t('regex-x-literal', { ns: 'toolbox', defaultValue: 'The text “{{text}}”', text: row.arg ?? '' });
    case 'any':
      return t('regex-x-any', { ns: 'toolbox', defaultValue: 'Any one character (a line break only with the s flag)' });
    case 'digit':
      return t('regex-x-digit', { ns: 'toolbox', defaultValue: 'A digit, 0 to 9' });
    case 'not-digit':
      return t('regex-x-not-digit', { ns: 'toolbox', defaultValue: 'Anything but a digit' });
    case 'word':
      return t('regex-x-word', { ns: 'toolbox', defaultValue: 'A letter, digit or underscore' });
    case 'not-word':
      return t('regex-x-not-word', { ns: 'toolbox', defaultValue: 'Anything but a letter, digit or underscore' });
    case 'space':
      return t('regex-x-space', { ns: 'toolbox', defaultValue: 'A space, tab or line break' });
    case 'not-space':
      return t('regex-x-not-space', { ns: 'toolbox', defaultValue: 'Anything but a space, tab or line break' });
    case 'word-boundary':
      return t('regex-x-word-boundary', { ns: 'toolbox', defaultValue: 'The edge of a word' });
    case 'not-word-boundary':
      return t('regex-x-not-word-boundary', { ns: 'toolbox', defaultValue: 'Not at the edge of a word' });
    case 'start':
      return t('regex-x-start', { ns: 'toolbox', defaultValue: 'The start of the text (of each line with the m flag)' });
    case 'end':
      return t('regex-x-end', { ns: 'toolbox', defaultValue: 'The end of the text (of each line with the m flag)' });
    case 'tab':
      return t('regex-x-tab', { ns: 'toolbox', defaultValue: 'A tab' });
    case 'newline':
      return t('regex-x-newline', { ns: 'toolbox', defaultValue: 'A line break' });
    case 'return':
      return t('regex-x-return', { ns: 'toolbox', defaultValue: 'A carriage return' });
    case 'escaped':
      return t('regex-x-escaped', { ns: 'toolbox', defaultValue: 'The character “{{text}}”', text: row.arg ?? '' });
    case 'unicode-property':
      return row.negated
        ? t('regex-x-unicode-not', {
            ns: 'toolbox',
            defaultValue: 'A character without the Unicode property {{name}}',
            name: row.arg ?? '',
          })
        : t('regex-x-unicode', {
            ns: 'toolbox',
            defaultValue: 'A character with the Unicode property {{name}}',
            name: row.arg ?? '',
          });
    case 'char-code':
      return t('regex-x-char-code', { ns: 'toolbox', defaultValue: 'The character with code {{code}}', code: row.arg ?? '' });
    case 'backreference':
      return t('regex-x-backreference', {
        ns: 'toolbox',
        defaultValue: 'The same text that group {{ref}} matched',
        ref: row.arg ?? '',
      });
    case 'set':
      return t('regex-x-set', { ns: 'toolbox', defaultValue: 'One character from: {{set}}', set: row.arg ?? '' });
    case 'not-set':
      return t('regex-x-not-set', { ns: 'toolbox', defaultValue: 'One character not in: {{set}}', set: row.arg ?? '' });
    case 'group':
      return t('regex-x-group', { ns: 'toolbox', defaultValue: 'Start of capture group {{index}}', index: row.index ?? 0 });
    case 'named-group':
      return t('regex-x-named-group', {
        ns: 'toolbox',
        defaultValue: 'Start of capture group {{index}}, named {{name}}',
        index: row.index ?? 0,
        name: row.arg ?? '',
      });
    case 'non-capturing':
      return t('regex-x-non-capturing', { ns: 'toolbox', defaultValue: 'Start of a group that is not captured' });
    case 'lookahead':
      return t('regex-x-lookahead', { ns: 'toolbox', defaultValue: 'Only if what follows is:' });
    case 'not-lookahead':
      return t('regex-x-not-lookahead', { ns: 'toolbox', defaultValue: 'Only if what follows is not:' });
    case 'lookbehind':
      return t('regex-x-lookbehind', { ns: 'toolbox', defaultValue: 'Only if what comes before is:' });
    case 'not-lookbehind':
      return t('regex-x-not-lookbehind', { ns: 'toolbox', defaultValue: 'Only if what comes before is not:' });
    case 'or':
      return t('regex-x-or', { ns: 'toolbox', defaultValue: 'Or, instead match what comes next' });
    case 'zero-or-more':
      return t('regex-x-zero-or-more', { ns: 'toolbox', defaultValue: 'Repeated any number of times, or not at all{{lazy}}', lazy });
    case 'one-or-more':
      return t('regex-x-one-or-more', { ns: 'toolbox', defaultValue: 'Repeated one or more times{{lazy}}', lazy });
    case 'optional':
      return t('regex-x-optional', { ns: 'toolbox', defaultValue: 'Optional: once or not at all{{lazy}}', lazy });
    case 'exactly':
      return t('regex-x-exactly', { ns: 'toolbox', defaultValue: 'Repeated exactly {{n}} times', n: row.min ?? 0 });
    case 'at-least':
      return t('regex-x-at-least', { ns: 'toolbox', defaultValue: 'Repeated {{n}} or more times{{lazy}}', n: row.min ?? 0, lazy });
    case 'between':
      return t('regex-x-between', {
        ns: 'toolbox',
        defaultValue: 'Repeated {{min}} to {{max}} times{{lazy}}',
        min: row.min ?? 0,
        max: row.max ?? 0,
        lazy,
      });
  }
}

export function RegexTool() {
  const { t } = useTranslation('toolbox');
  const { data: session } = useSession();
  const patternId = useId();
  const textId = useId();
  const replaceId = useId();
  const recipeId = useId();
  const aiId = useId();
  const examplesId = useId();
  const patternRef = useRef<HTMLInputElement>(null);
  /** Where the cursor goes once an inserted block has rendered into the field. */
  const pendingCursor = useRef<number | null>(null);
  const [pattern, setPattern] = useState('');
  const [flags, setFlags] = useState<Set<RegexFlag>>(() => new Set<RegexFlag>(['g']));
  const [text, setText] = useState('');
  const [replacement, setReplacement] = useState('');
  const [recipe, setRecipe] = useState('');
  const [aiPrompt, setAiPrompt] = useState('');
  const [ai, setAi] = useState<{ busy: boolean; error: boolean; explanation: string }>({
    busy: false,
    error: false,
    explanation: '',
  });
  const [examples, setExamples] = useState('');
  const [exampleMiss, setExampleMiss] = useState(false);
  const subject = useDeferredValue(text);
  const deferredPattern = useDeferredValue(pattern);

  const flagLabel = (flag: RegexFlag): string => {
    switch (flag) {
      case 'g':
        return t('regex-flag-g', { defaultValue: 'Global (g): every match' });
      case 'i':
        return t('regex-flag-i', { defaultValue: 'Ignore case (i)' });
      case 'm':
        return t('regex-flag-m', { defaultValue: 'Multiline (m): ^ and $ per line' });
      case 's':
        return t('regex-flag-s', { defaultValue: 'Dot all (s): . matches line breaks' });
      case 'u':
        return t('regex-flag-u', { defaultValue: 'Unicode (u)' });
      case 'y':
        return t('regex-flag-y', { defaultValue: 'Sticky (y)' });
    }
  };

  const flagString = [...flags].join('');
  const compiled = useMemo(
    () => (deferredPattern ? compileRegex(deferredPattern, flagString) : null),
    [deferredPattern, flagString],
  );
  const result = useMemo(() => (compiled?.ok ? findMatches(compiled.regex, subject) : null), [compiled, subject]);
  const segments = useMemo(() => (result ? segmentText(subject, result.matches) : []), [result, subject]);
  const replaced = useMemo(
    () => (compiled?.ok && replacement !== '' ? replacePreview(compiled.regex, subject, replacement) : null),
    [compiled, subject, replacement],
  );
  // A pattern pasted as a literal (/ab+c/gi) is read without its slashes, as the matcher does.
  const source = useMemo(() => /^\/(.*)\/[a-z]*$/s.exec(deferredPattern)?.[1] ?? deferredPattern, [deferredPattern]);
  const outline = useMemo(() => explainRegex(source), [source]);

  const toggle = (flag: RegexFlag, on: boolean) =>
    setFlags((prev) => {
      const next = new Set(prev);
      if (on) next.add(flag);
      else next.delete(flag);
      return next;
    });

  const applyFlags = (letters: string) =>
    setFlags(new Set(REGEX_FLAGS.filter((f) => letters.includes(f))));

  const insert = (block: RegexBlock) => {
    const el = patternRef.current;
    const start = el?.selectionStart ?? pattern.length;
    const end = el?.selectionEnd ?? pattern.length;
    const next = insertAt(pattern, start, end, block.snippet, block.cursorBack);
    pendingCursor.current = next.cursor;
    setPattern(next.text);
  };

  useLayoutEffect(() => {
    const at = pendingCursor.current;
    if (at === null) return;
    pendingCursor.current = null;
    patternRef.current?.focus();
    patternRef.current?.setSelectionRange(at, at);
  }, [pattern]);

  const chooseRecipe = (id: string) => {
    setRecipe(id);
    const found = RECIPES.find((r) => r.id === id);
    if (!found) return;
    setPattern(found.pattern);
    applyFlags(found.flags);
    setText(found.sample);
  };

  const suggest = () => {
    const found = suggestFromExamples(examples);
    setExampleMiss(found === null);
    if (found === null) return;
    setPattern(found);
    applyFlags(needsUnicodeFlag(found) ? 'gmu' : 'gm');
    setText(examples);
    setRecipe('');
  };

  const askAi = async () => {
    setAi({ busy: true, error: false, explanation: '' });
    try {
      const answer = await api(regexAiApi, {
        body: {
          prompt: aiPrompt.trim(),
          pattern: pattern.trim() || undefined,
          sample: text.trim() ? text.slice(0, REGEX_AI_LIMITS.sample) : undefined,
        },
        timeoutMs: AI_TIMEOUT_MS,
      });
      setPattern(answer.pattern);
      applyFlags(answer.flags);
      setRecipe('');
      setAi({ busy: false, error: false, explanation: answer.explanation });
    } catch {
      setAi({ busy: false, error: true, explanation: '' });
    }
  };

  return (
    <ToolFrame slug="regex">
      <div className="flex flex-col gap-2">
        <div className="flex min-h-9 items-center justify-between gap-3">
          <Label htmlFor={patternId}>{t('regex-pattern', { defaultValue: 'Pattern' })}</Label>
          <CopyButton value={pattern} disabled={!pattern} label={t('regex-copy-pattern', { defaultValue: 'Copy pattern' })} />
        </div>
        <Input
          id={patternId}
          ref={patternRef}
          value={pattern}
          onChange={(e) => setPattern(e.target.value)}
          spellCheck={false}
          autoComplete="off"
          dir="ltr"
          className="font-mono"
          placeholder={t('regex-pattern-placeholder', { defaultValue: 'For example: (?<year>\\d{4})-(\\d{2})' })}
          aria-invalid={compiled && !compiled.ok ? true : undefined}
        />
        {compiled && !compiled.ok && <FieldError>{compiled.message}</FieldError>}
      </div>

      <div className="flex flex-col gap-2">
        <Label htmlFor={textId}>{t('regex-text', { defaultValue: 'Test text' })}</Label>
        <Textarea
          id={textId}
          value={text}
          onChange={(e) => setText(e.target.value)}
          rows={8}
          spellCheck={false}
          dir="ltr"
          className="font-mono"
        />
      </div>

      {result && (
        <ToolSection
          title={
            result.truncated
              ? t('regex-matches-capped', {
                  defaultValue_one: 'First {{count}} match',
                  defaultValue: 'First {{count}} matches',
                  count: MAX_MATCHES,
                })
              : t('regex-matches', {
                  defaultValue_one: '{{count}} match',
                  defaultValue: '{{count}} matches',
                  count: result.matches.length,
                })
          }
        >
          {subject && (
            <p dir="ltr" className="whitespace-pre-wrap break-all py-3 font-mono text-sm">
              {segments.map((seg, i) =>
                seg.match === -1 ? (
                  <span key={i}>{seg.text}</span>
                ) : (
                  <mark key={i} className="rounded-site-sm bg-site-text text-site-bg">
                    {seg.text}
                  </mark>
                ),
              )}
            </p>
          )}
          {result.matches.length > 0 && (
            <ol>
              {result.matches.slice(0, LIST_LIMIT).map((m, i) => (
                <li key={i} className="flex flex-col gap-1 rule-row py-2">
                  <span className="flex items-baseline justify-between gap-3">
                    <span className="min-w-0 break-all font-mono text-sm">{m.value === '' ? '∅' : m.value}</span>
                    <span className="t-meta shrink-0">
                      {t('regex-span', { defaultValue: '{{start}}–{{end}}', start: m.start, end: m.end })}
                    </span>
                  </span>
                  {m.groups.map((g) => (
                    <span key={g.index} className="t-meta flex gap-2">
                      <span>{g.name ? `${g.index} ${g.name}` : g.index}</span>
                      <span className="break-all text-site-text">
                        {g.value ?? t('regex-group-unmatched', { defaultValue: 'did not take part' })}
                      </span>
                    </span>
                  ))}
                </li>
              ))}
            </ol>
          )}
        </ToolSection>
      )}

      <fieldset className="grid gap-x-6 sm:grid-cols-2">
        <legend className="t-label pb-1">{t('regex-flags', { defaultValue: 'Flags' })}</legend>
        {REGEX_FLAGS.map((flag) => (
          <ToolSwitch
            key={flag}
            label={flagLabel(flag)}
            checked={flags.has(flag)}
            onCheckedChange={(on) => toggle(flag, on)}
          />
        ))}
      </fieldset>

      <ToolSection title={t('regex-build', { defaultValue: 'Build it' })}>
        <p className="t-body text-site-text-muted">
          {t('regex-build-hint', {
            defaultValue: 'Click a piece to add it to the pattern at the cursor, or start from a ready-made recipe.',
          })}
        </p>
        <div className="flex flex-wrap gap-2">
          {BLOCKS.map((block) => (
            <Button key={block.id} variant="default" size="sm" onClick={() => insert(block)} title={block.snippet}>
              {blockLabel(t, block.id)}
              <span className="t-meta" dir="ltr" aria-hidden>
                {block.snippet}
              </span>
            </Button>
          ))}
        </div>
        <div className="flex flex-col gap-2">
          <Label htmlFor={recipeId}>{t('regex-recipe', { defaultValue: 'Start from a recipe' })}</Label>
          <Select id={recipeId} value={recipe} onChange={(e) => chooseRecipe(e.target.value)}>
            <option value="">{t('regex-recipe-none', { defaultValue: 'Choose a recipe' })}</option>
            {RECIPES.map((r) => (
              <option key={r.id} value={r.id}>
                {recipeLabel(t, r.id)}
              </option>
            ))}
          </Select>
        </div>
      </ToolSection>

      <ToolSection title={t('regex-examples', { defaultValue: 'Build it from examples' })}>
        <Label htmlFor={examplesId} className="t-body text-site-text-muted">
          {t('regex-examples-hint', {
            defaultValue: 'One example per line. If they share a shape, you get a pattern that fits all of them.',
          })}
        </Label>
        <Textarea
          id={examplesId}
          value={examples}
          onChange={(e) => {
            setExamples(e.target.value);
            setExampleMiss(false);
          }}
          rows={4}
          spellCheck={false}
          dir="ltr"
          className="font-mono"
          placeholder={'555-1234\n555-9876'}
        />
        <div>
          <Button variant="default" onClick={suggest} disabled={!examples.trim()}>
            {t('regex-examples-go', { defaultValue: 'Suggest a pattern' })}
          </Button>
        </div>
        {exampleMiss && (
          <FieldError>
            {t('regex-examples-miss', {
              defaultValue: 'These examples do not share one shape. Try fewer, or describe them to the AI helper.',
            })}
          </FieldError>
        )}
      </ToolSection>

      <ToolSection title={t('regex-ai', { defaultValue: 'Describe it' })}>
        {!session ? (
          <p className="t-body text-site-text-muted">
            <Link to="/login" className="underline">
              {t('regex-ai-sign-in', { defaultValue: 'Sign in' })}
            </Link>{' '}
            {t('regex-ai-sign-in-rest', { defaultValue: 'to have the AI helper write a pattern from a description.' })}
          </p>
        ) : (
          <>
            <Label htmlFor={aiId} className="t-body text-site-text-muted">
              {t('regex-ai-hint', {
                defaultValue:
                  'Say what you want to match in plain words. With a pattern and test text filled in, it fixes or extends that instead.',
              })}
            </Label>
            <Textarea
              id={aiId}
              value={aiPrompt}
              onChange={(e) => setAiPrompt(e.target.value)}
              rows={3}
              maxLength={REGEX_AI_LIMITS.prompt}
              placeholder={t('regex-ai-placeholder', {
                defaultValue: 'Order numbers like ORD-2026-00123, but only the 2026 ones',
              })}
            />
            <div>
              <Button
                variant="primary"
                onClick={askAi}
                loading={ai.busy}
                disabled={aiPrompt.trim().length < 3}
              >
                <Sparkles aria-hidden />
                {t('regex-ai-go', { defaultValue: 'Write the pattern' })}
              </Button>
            </div>
            <p className="t-meta">
              {t('regex-ai-privacy', {
                defaultValue:
                  'Pressing the button sends your description, the current pattern and the first 2,000 characters of your test text to our AI service. Nothing is sent otherwise.',
              })}
            </p>
            {ai.error && (
              <FieldError>
                {t('regex-ai-error', {
                  defaultValue: 'The AI helper could not write a usable pattern. Try rewording, or try again shortly.',
                })}
              </FieldError>
            )}
            {ai.explanation && (
              <p className="t-body" role="status">
                {ai.explanation}
              </p>
            )}
          </>
        )}
      </ToolSection>


      {outline.length > 0 && (
        <ToolSection title={t('regex-outline', { defaultValue: 'What it does' })}>
          <ol>
            {outline.map((row, i) => (
              <li
                key={i}
                className="rule-row flex flex-col gap-1 py-2 sm:flex-row sm:items-baseline sm:gap-4"
                style={{ paddingInlineStart: `${row.depth * 1.25}rem` }}
              >
                <code dir="ltr" className="shrink-0 break-all font-mono text-sm sm:w-40">
                  {row.token}
                </code>
                <span className="t-body min-w-0 text-site-text-muted">{explainText(t, row)}</span>
              </li>
            ))}
          </ol>
        </ToolSection>
      )}

      {compiled?.ok && (
        <ToolSection title={t('regex-code', { defaultValue: 'Use it in code' })}>
          {(
            [
              ['js-literal', t('regex-code-js', { defaultValue: 'JavaScript' })],
              ['js-constructor', t('regex-code-js-new', { defaultValue: 'JavaScript, from a string' })],
              ['python', t('regex-code-python', { defaultValue: 'Python' })],
            ] as const
          ).map(([language, label]) => {
            const code = exportPattern(source, flagString, language);
            return (
              <ResultRow key={language} label={label} value={code} action={<CopyButton value={code} />} />
            );
          })}
        </ToolSection>
      )}

      {compiled?.ok && (
        <ToolSection
          title={t('regex-replace', { defaultValue: 'Replace' })}
          action={replaced !== null ? <CopyButton value={replaced} /> : undefined}
        >
          <Label htmlFor={replaceId} className="sr-only">
            {t('regex-replacement', { defaultValue: 'Replacement' })}
          </Label>
          <Input
            id={replaceId}
            value={replacement}
            onChange={(e) => setReplacement(e.target.value)}
            spellCheck={false}
            dir="ltr"
            className="font-mono"
            placeholder={t('regex-replacement-placeholder', { defaultValue: 'Replacement, for example $2/$<year>' })}
          />
          {replaced !== null && <p className="whitespace-pre-wrap break-all font-mono text-sm">{replaced}</p>}
        </ToolSection>
      )}
    </ToolFrame>
  );
}
