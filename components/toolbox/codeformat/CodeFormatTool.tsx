import { useDeferredValue, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Tabs } from '@/components/ui/tabs';
import { AreaField, LabeledSelect } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { CODE_LANGUAGES, beautify, minifyCss, minifyHtml, minifyJs, minifyJson, type CodeLanguage, type CodeResult } from '@/lib/toolbox/code-format';

type Mode = 'beautify' | 'minify';

const SAMPLES: Record<CodeLanguage, string> = {
  javascript: 'function greet(name){const msg="Hello, "+name+"!";console.log(msg);return msg}',
  typescript: 'interface User{id:number;name:string}\nconst names=(users:User[]):string[]=>users.map(u=>u.name)',
  css: '.card{margin:0 auto;padding:16px;color:#333}.card>h2{font-size:1.25rem}',
  html: '<div class="card"><h2>Title</h2><p>Some <b>bold</b> text.</p><ul><li>One</li><li>Two</li></ul></div>',
  json: '{"name":"toolbox","tools":["json","css"],"nested":{"ok":true}}',
};

export function CodeFormatTool() {
  const { t } = useTranslation('toolbox');
  const [language, setLanguage] = useState<CodeLanguage>('javascript');
  const [mode, setMode] = useState<Mode>('beautify');
  const [indent, setIndent] = useState('2');
  const [tabs, setTabs] = useState(false);
  const [code, setCode] = useState(SAMPLES.javascript);
  const [result, setResult] = useState<CodeResult | 'unsupported'>({ ok: true, text: '' });
  const input = useDeferredValue(code);

  const languageName = (l: CodeLanguage): string => {
    switch (l) {
      case 'javascript':
        return 'JavaScript';
      case 'typescript':
        return 'TypeScript';
      case 'css':
        return 'CSS';
      case 'html':
        return 'HTML';
      case 'json':
        return 'JSON';
    }
  };

  // Prettier and Terser load on first use; a newer run wins and the older one's answer is dropped.
  useEffect(() => {
    let cancelled = false;
    const run = async (): Promise<CodeResult | 'unsupported'> => {
      if (mode === 'beautify') return beautify(input, language, Number(indent), tabs);
      if (language === 'css') return { ok: true, text: minifyCss(input) };
      if (language === 'html') return { ok: true, text: minifyHtml(input) };
      if (language === 'json') return minifyJson(input);
      if (language === 'javascript') return minifyJs(input);
      return 'unsupported';
    };
    void run().then((r) => {
      if (!cancelled) setResult(r);
    });
    return () => {
      cancelled = true;
    };
  }, [input, language, mode, indent, tabs]);

  const output = result !== 'unsupported' && result.ok ? result.text : '';
  const size = (s: string) => new TextEncoder().encode(s).length;

  return (
    <ToolFrame slug="codeformat">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('cf-mode', { defaultValue: 'What to do' })}
        tabs={[
          { id: 'beautify', label: t('cf-beautify', { defaultValue: 'Beautify' }) },
          { id: 'minify', label: t('cf-minify', { defaultValue: 'Minify' }) },
        ]}
      />
      <div className="grid gap-4 sm:grid-cols-2">
        <LabeledSelect
          label={t('cf-language', { defaultValue: 'Language' })}
          value={language}
          onChange={(l: CodeLanguage) => {
            setLanguage(l);
            setCode(SAMPLES[l]);
          }}
          options={CODE_LANGUAGES.map((l) => ({ value: l, label: languageName(l) }))}
        />
        {mode === 'beautify' && (
          <LabeledSelect
            label={t('cf-indent', { defaultValue: 'Indent' })}
            value={indent}
            onChange={setIndent}
            options={[
              { value: '2', label: t('cf-indent-2', { defaultValue: '2 spaces' }) },
              { value: '4', label: t('cf-indent-4', { defaultValue: '4 spaces' }) },
            ]}
          />
        )}
      </div>
      {mode === 'beautify' && <ToolSwitch label={t('cf-tabs', { defaultValue: 'Indent with tabs' })} checked={tabs} onCheckedChange={setTabs} />}
      <AreaField label={t('cf-input', { defaultValue: 'Code' })} value={code} onChange={setCode} rows={9} invalid={result !== 'unsupported' && !result.ok} />
      {result === 'unsupported' && <FieldError>{t('cf-unsupported', { defaultValue: 'TypeScript cannot be minified here. Beautify it, or compile it to JavaScript first.' })}</FieldError>}
      {result !== 'unsupported' && !result.ok && <FieldError>{result.message}</FieldError>}
      {result !== 'unsupported' && result.ok && (
        <>
          <AreaField label={mode === 'beautify' ? t('cf-beautified', { defaultValue: 'Formatted' }) : t('cf-minified', { defaultValue: 'Minified' })} value={output} readOnly rows={10} />
          {mode === 'minify' && output && (
            <ResultRow label={t('cf-saved', { defaultValue: 'Size' })} value={`${size(input)} B → ${size(output)} B`} />
          )}
        </>
      )}
    </ToolFrame>
  );
}
