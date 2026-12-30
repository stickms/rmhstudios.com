import type { Domain } from "./cases";
import { discovery } from "./discovery";
import { history } from "./history";
import { home } from "./home";
import { library } from "./library";
import { news } from "./news";
import { posts } from "./posts";
import { preferences } from "./preferences";
import { saves } from "./saves";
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
  saves,
  history,
  library,
];
