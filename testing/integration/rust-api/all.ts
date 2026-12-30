import type { Domain } from "./cases";
import { discovery } from "./discovery";
import { home } from "./home";
import { news } from "./news";
import { posts } from "./posts";
import { preferences } from "./preferences";
import { settings } from "./settings";
import { viewer } from "./viewer";

export const domains: Domain[] = [
  news,
  posts,
  settings,
  viewer,
  home,
  preferences,
  discovery,
];
