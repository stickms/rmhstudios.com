import type { Domain } from "./cases";
import { news } from "./news";
import { posts } from "./posts";
import { settings } from "./settings";
import { shop } from "./shop";
import { viewer } from "./viewer";
import { creator } from "./creator";
import { creations } from "./creations";
import { predictions } from "./predictions";
import { builds } from "./builds";
import { themes } from "./themes";
import { market } from "./market";

export const domains: Domain[] = [news, posts, settings, viewer, shop, themes, market, builds, creator, creations, predictions];
