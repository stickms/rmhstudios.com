/**
 * The programs of others that the Rust book reader hosts (web-rs/crates/ui/src/browser/reader/), as a widget of the
 * island build: pdf.js, opened as React's reader opens it, and epub-ts. Each is fetched when a book of its kind is.
 */
import { loadPdfjs, openPdf } from "@/lib/library/pdfjs";

Object.assign(window, {
  __rmhReader: {
    pdf: async (url: string) =>
      openPdf(await loadPdfjs(), { kind: "url", url }),
    epub: () => import("@likecoin/epub-ts"),
  },
});
