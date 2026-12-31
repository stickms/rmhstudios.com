/**
 * Reads a picked book (page count, cover, opening text) for the upload dialog of the /library that Rust draws
 * (web-rs/crates/ui/src/browser/library_upload.rs), with the same pdf.js and EPUB reader as React's dialog. A widget of
 * the island build (vite.islands.config.ts), loaded when the first file is picked.
 */
import { analyzeBook } from '@/lib/library/pdf-client';

(window as Window & { __rmhAnalyzeBook?: typeof analyzeBook }).__rmhAnalyzeBook = analyzeBook;
