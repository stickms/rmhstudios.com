/**
 * What Dunesday in Rust takes from the TypeScript as data (`pnpm games:tables dunesday`): the watch list, and the
 * desktop's icons as the React component draws them, with each gradient's id left open.
 */
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { Icon, type IconName } from "../../../components/dunesday/os/icons";
import { TITLES } from "../../../lib/dunesday/titles";

const NAMES: IconName[] = [
  "computer",
  "drive",
  "folder",
  "folder-docs",
  "folder-pics",
  "folder-music",
  "folder-videos",
  "folder-downloads",
  "folder-user",
  "film",
  "film-watched",
  "series",
  "txt",
  "image",
  "file",
  "recycle-empty",
  "recycle-full",
  "planner",
  "calendar",
  "messenger",
  "sync",
  "player",
  "notepad",
  "paint",
  "photos",
  "calculator",
  "cmd",
  "taskmgr",
  "ie",
  "minesweeper",
  "solitaire",
  "spider",
  "personalize",
  "aquarium",
  "about",
  "run",
  "welcome",
  "link",
  "warning",
  "info",
  "error",
  "question",
  "lock",
  "shield",
];

/** What is inside the `svg`, which Rust writes itself for the size. */
const inside = (name: IconName) =>
  renderToStaticMarkup(createElement(Icon, { name }))
    .replace(/^<svg[^>]*>/, "")
    .replace(/<\/svg>$/, "")
    .replace(/_R_[0-9A-Za-z]*_|«[^»]*»/g, "@u@");

export default {
  titles: TITLES,
  icons: Object.fromEntries(NAMES.map((name) => [name, inside(name)])),
};
