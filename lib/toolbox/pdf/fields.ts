/** Fills in a PDF's form. */
import { PDFBool, PDFCheckBox, PDFDict, PDFDropdown, PDFName, PDFOptionList, PDFRadioGroup, PDFTextField, StandardFonts, type PDFDocument, type PDFFont } from '@cantoo/pdf-lib';
import type { FieldValue } from './edits';

const has = (font: PDFFont, text: string) => {
  const known = new Set(font.getCharacterSet());
  return Array.from(text).every((c) => c === '\n' || known.has(c.codePointAt(0)!));
};

export async function fillFields(doc: PDFDocument, values: Readonly<Record<string, FieldValue>>): Promise<void> {
  const names = Object.keys(values);
  if (!names.length) return;
  const form = doc.getForm();
  const font = await doc.embedFont(StandardFonts.Helvetica);
  let undrawn = false;
  for (const name of names) {
    const field = form.getFieldMaybe(name);
    const value = values[name]!;
    if (!field) continue;
    const text = typeof value === 'string' ? value : Array.isArray(value) ? value.join('') : '';
    if (field instanceof PDFTextField && typeof value === 'string') {
      const most = field.getMaxLength();
      field.setText(most === undefined ? value : value.slice(0, most));
    } else if ((field instanceof PDFDropdown || field instanceof PDFOptionList) && typeof value !== 'boolean') {
      const chosen = (typeof value === 'string' ? [value] : [...value]).filter(Boolean);
      if (chosen.length) field.select(chosen);
      else field.clear();
    } else if (field instanceof PDFCheckBox) {
      if (value) field.check();
      else field.uncheck();
      continue;
    } else if (field instanceof PDFRadioGroup && typeof value === 'string') {
      if (value) field.select(value);
      else field.clear();
      continue;
    } else continue;
    if (has(font, text)) field.updateAppearances(font);
    else {
      // The form's own font lacks these letters. Whatever opens the file draws the field with one that has them.
      for (const widget of field.acroField.getWidgets()) widget.dict.delete(PDFName.of('AP'));
      undrawn = true;
    }
  }
  const dict = doc.catalog.lookup(PDFName.of('AcroForm'));
  if (undrawn && dict instanceof PDFDict) dict.set(PDFName.of('NeedAppearances'), PDFBool.True);
}
