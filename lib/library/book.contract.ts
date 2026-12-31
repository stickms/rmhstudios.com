/**
 * Contract for one book as the reader opens it (the Rust reader's page asks it). Client-safe: types only.
 */
import { endpoint } from "@/lib/contract/endpoint";
import type { LibraryBook } from "@/lib/library/library";

export const getBookApi = endpoint<{
  res: { book: LibraryBook };
}>()({
  method: "GET",
  path: "/api/library/$slug",
});
