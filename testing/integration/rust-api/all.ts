import type { Domain } from "./cases";
import { news } from "./news";
import { posts } from "./posts";
import { settings } from "./settings";
import { viewer } from "./viewer";

export const domains: Domain[] = [news, posts, settings, viewer];
