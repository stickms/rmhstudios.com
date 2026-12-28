/**
 * Files off the clipboard, for the tools that take a file. They arrive two ways: a paste event (a keyboard, or a phone's
 * own Paste command), and `navigator.clipboard.read()`, which a Paste button uses. A browser gives the second only
 * pictures and text, never a video, a sound or a document.
 */

type Named = Pick<File, 'name' | 'type'>;

/** Whether a file field with this `accept` would offer `file`. Without one, every file fits. */
export function acceptsFile(file: Named, accept?: string): boolean {
  if (!accept) return true;
  const name = file.name.toLowerCase();
  const type = file.type.toLowerCase();
  return accept
    .toLowerCase()
    .split(',')
    .map((rule) => rule.trim())
    .some((rule) => {
      if (rule.startsWith('.')) return name.endsWith(rule);
      return rule.endsWith('/*') ? type.startsWith(rule.slice(0, -1)) : rule !== '' && type === rule;
    });
}

/** What a Paste button can bring in: a picture, which every browser hands over as a PNG. */
export const pasteButtonHelps = (accept?: string): boolean => acceptsFile({ name: 'pasted.png', type: 'image/png' }, accept);

/** The files in a paste event, or none when the paste belongs to the text field it landed in. */
export function filesFromPaste(data: Pick<DataTransfer, 'files' | 'types'> | null, target: { closest?: (selector: string) => unknown } | null): File[] {
  const files = Array.from(data?.files ?? []);
  if (files.length === 0) return [];
  if (target?.closest?.('[contenteditable="true"]')) return [];
  // A copied spreadsheet cell or document is text and a picture of it at once: in a text field the text is wanted.
  if (data!.types.includes('text/plain') && target?.closest?.('input:not([type="file"]), textarea')) return [];
  return files;
}

const EXTENSION: Readonly<Record<string, string>> = { 'image/jpeg': 'jpg', 'image/svg+xml': 'svg' };

/** The pictures in what `navigator.clipboard.read()` gave, as named files. Text is left out. */
export async function filesFromClipboard(items: readonly Pick<ClipboardItem, 'types' | 'getType'>[]): Promise<File[]> {
  const out: File[] = [];
  for (const item of items) {
    // One item is one thing in several formats, so one of them is enough.
    const type = item.types.find((t) => t.startsWith('image/'));
    if (!type) continue;
    const blob = await item.getType(type);
    const ext = EXTENSION[type] ?? type.slice('image/'.length);
    out.push(new File([blob], `pasted.${ext}`, { type }));
  }
  return out;
}
