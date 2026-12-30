import { readdirSync } from "node:fs";
import type { Domain } from "./cases";

const isDomain = (value: unknown): value is Domain =>
  typeof value === "object" && value !== null && "cases" in value;

/** What these make is in the cases of other domains too, so they come first, in this order. */
const FIRST = ["posts", "news", "messages"];

const names = readdirSync(import.meta.dirname)
  .map((name) => name.replace(/\.ts$/, ""))
  .filter((name) => name !== "all" && !FIRST.includes(name));

/** Every `Domain` that a file of this folder exports. No list, so that two machines never edit the same one. */
export const domains: Domain[] = (
  await Promise.all(
    [...FIRST, ...names].map(
      (name) => import(`./${name}.ts`) as Promise<Record<string, unknown>>,
    ),
  )
).flatMap((module) => Object.values(module).filter(isDomain));
