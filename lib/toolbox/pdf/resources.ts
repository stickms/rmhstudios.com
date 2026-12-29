import { PDFDict, PDFName, type PDFContext, type PDFObject } from '@cantoo/pdf-lib';
import { lookup } from './content';

/**
 * What a page or a form names in its operators: fonts, pictures, settings. Pages often share one list, so a change is
 * made to a copy.
 */
export class Resources {
  readonly dict: PDFDict;
  private readonly own = new Set<string>();
  private readonly names = new Map<PDFObject, string>();
  private next = 1;

  constructor(
    private readonly context: PDFContext,
    from: PDFDict | undefined,
  ) {
    this.dict = from ? from.clone(context) : context.obj({});
  }

  /** Puts `value` in the list and gives the name it has there. */
  add(kind: 'Font' | 'XObject' | 'ExtGState', value: PDFObject): string {
    const known = this.names.get(value);
    if (known) return known;
    let list = lookup(this.dict, kind, PDFDict);
    if (!list || !this.own.has(kind)) {
      list = list ? list.clone(this.context) : this.context.obj({});
      this.dict.set(PDFName.of(kind), list);
      this.own.add(kind);
    }
    let name: string;
    do name = `Rmh${this.next++}`;
    while (list.has(PDFName.of(name)));
    list.set(PDFName.of(name), value);
    this.names.set(value, name);
    return name;
  }
}
