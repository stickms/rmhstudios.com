import { useRef, useState } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { AreaField } from '@/components/toolbox/fields';
import { ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';

const SAMPLE = `# A heading

Some **bold**, some *italic* and a [link](https://example.com).

- A list
- With [x] items

> A quotation.

| Tool | Where |
| ---- | ----- |
| JSON | /tools/json |

\`inline code\` and a block:

\`\`\`js
console.log('hello');
\`\`\`
`;

export function MarkdownTool() {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState(SAMPLE);
  const preview = useRef<HTMLDivElement>(null);
  const [html, setHtml] = useState('');

  return (
    <ToolFrame slug="markdown">
      <AreaField label={t('markdown-input', { defaultValue: 'Markdown' })} value={text} onChange={setText} rows={12} />
      <ToolSection
        title={t('markdown-preview', { defaultValue: 'Preview' })}
        action={
          // The HTML is read from the rendered preview at the moment of the press, so it is exactly what is on screen.
          <CopyButton
            value={html}
            label={t('markdown-copy-html', { defaultValue: 'Copy as HTML' })}
            onPointerEnter={() => setHtml(preview.current?.innerHTML ?? '')}
            onFocus={() => setHtml(preview.current?.innerHTML ?? '')}
            onPointerDown={() => setHtml(preview.current?.innerHTML ?? '')}
          />
        }
      >
        <div
          ref={preview}
          className="t-prose flex min-w-0 flex-col gap-3 break-words [&_a]:underline [&_blockquote]:border-s-2 [&_blockquote]:border-site-border [&_blockquote]:ps-4 [&_blockquote]:text-site-text-muted [&_code]:font-mono [&_code]:text-sm [&_h1]:t-title [&_h2]:t-heading [&_h3]:t-heading [&_hr]:border-site-border [&_ol]:list-decimal [&_ol]:ps-6 [&_pre]:overflow-x-auto [&_pre]:rounded-site [&_pre]:bg-site-bg-subtle [&_pre]:p-3 [&_table]:w-full [&_td]:border-b [&_td]:border-site-border [&_td]:px-2 [&_td]:py-1.5 [&_th]:border-b [&_th]:border-site-border [&_th]:px-2 [&_th]:py-1.5 [&_th]:text-start [&_ul]:list-disc [&_ul]:ps-6"
        >
          <ReactMarkdown
            remarkPlugins={[remarkGfm]}
            components={{
              a: ({ node: _node, children, ...props }) => (
                <a {...props} target="_blank" rel="noreferrer noopener">
                  {children}
                </a>
              ),
            }}
          >
            {text}
          </ReactMarkdown>
        </div>
      </ToolSection>
    </ToolFrame>
  );
}
