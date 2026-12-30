import type { Domain } from "./cases";
import { communities } from "./communities";
import { follows } from "./follows";
import { groups } from "./groups";
import { messages } from "./messages";
import { news } from "./news";
import { notifications } from "./notifications";
import { posts } from "./posts";
import { profile } from "./profile";
import { search } from "./search";
import { settings } from "./settings";
import { viewer } from "./viewer";

export const domains: Domain[] = [news, posts, settings, viewer, communities, follows, messages, profile, search, groups, notifications];
