import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import YAML from "yaml";
import { describe, expect, it } from "vitest";
import { awaitPrebuilds, judge } from "@/scripts/ci/await-prebuilds.mjs";

const root = resolve(__dirname, "../..");
const PARTS = ['rust-builder', 'rust-services', 'rust-client', 'rust-games-1', 'rust-games-2', 'rust-games-3', 'rust-games-4']; // prettier-ignore

type Job = { name: string; status: string; conclusion: string | null };
const jobs = (conclusion: string | null, parts = PARTS): Job[] => [
  { name: "build", status: "in_progress", conclusion: null },
  ...parts.map((part) => ({
    name: `prebuild (${part})`,
    status: conclusion ? "completed" : "in_progress",
    conclusion,
  })),
];

describe("await-prebuilds", () => {
  it("is done only when every prebuild succeeded", () => {
    expect(judge(jobs("success"), 7).state).toBe("done");
    expect(judge(jobs("success", PARTS.slice(1)), 7).state).toBe("wait");
    expect(judge(jobs(null), 7).state).toBe("wait");
    expect(judge([], 7).state).toBe("wait");
  });

  it.each(["failure", "cancelled", "skipped", "timed_out"])(
    "fails at once when one ended in %s",
    (conclusion) => {
      const one = [
        ...jobs(null, PARTS.slice(1)),
        ...jobs(conclusion, ["rust-builder"]),
      ];
      expect(judge(one, 7)).toEqual({
        state: "failed",
        queued: false,
        reason: `prebuild (rust-builder): ${conclusion}`,
      });
    },
  );

  const world = (answers: Array<Job[] | number>) => {
    let t = 0;
    return {
      now: () => t,
      sleep: async (ms: number) => void (t += ms),
      log: () => {},
      fetch: (async () => {
        const next = answers.length > 1 ? answers.shift()! : answers[0]!;
        return typeof next === "number"
          ? new Response("", { status: next })
          : Response.json({ jobs: next });
      }) as unknown as typeof fetch,
    };
  };
  const args = { count: 7, timeout: 60 };

  it("does not count the time a prebuild waits for a runner", async () => {
    const queued = jobs(null).map((job, i) =>
      i === 1 ? { ...job, status: "queued" } : job,
    );
    const unlisted = jobs(null, PARTS.slice(1));
    const long = (round: Job[]) => Array<Job[]>(20).fill(round); // 200 s of a 60 s timeout
    for (const waiting of [queued, unlisted]) {
      const run = [...long(waiting), jobs(null), jobs("success")];
      expect(await awaitPrebuilds(args, {}, world(run))).toMatchObject({
        ok: true,
      });
    }
    // Once all have a runner the timeout runs, from then.
    const world2 = world([...long(queued), jobs(null)]);
    expect(await awaitPrebuilds(args, {}, world2)).toMatchObject({ ok: false });
    expect(world2.now()).toBe(190_000 + 60_000);
  });

  it("gives up when the API stops answering", async () => {
    expect(await awaitPrebuilds(args, {}, world([502]))).toMatchObject({
      ok: false,
    });
  });

  it("keeps asking through a failed request, and gives up with an error at the timeout", async () => {
    expect(
      await awaitPrebuilds(args, {}, world([502, jobs(null), jobs("success")])),
    ).toMatchObject({ ok: true });
    const late = await awaitPrebuilds(args, {}, world([jobs(null)]));
    expect(late).toEqual({
      ok: false,
      reason: "gave up after 60 s: 0/7 prebuilds done",
    });
  });
});

describe("the Rust stages are compiled on their own runners, never beside Vite", () => {
  type Step = { name?: string; id?: string; uses?: string; run?: string; env?: Record<string, string>; with?: Record<string, string> }; // prettier-ignore
  type Workflow = {
    jobs: Record<
      string,
      { if?: string; needs?: string; strategy?: unknown; steps: Step[] }
    >;
  };
  const workflow = (name: string) =>
    YAML.parse(
      readFileSync(resolve(root, ".github/workflows", name), "utf8"),
    ) as Workflow;
  const deploy = workflow("deploy.yml").jobs;
  const candidate = workflow("candidate-image.yml").jobs;
  const checkout = (steps: Step[]) =>
    steps.find((s) => s.uses?.startsWith("actions/checkout@"))!;

  it("prebuilds the same parts from the same files on main as on a pull request", () => {
    expect(deploy.prebuild!.strategy).toEqual({
      "fail-fast": false,
      matrix: { part: PARTS },
    });
    expect(deploy.prebuild!.strategy).toEqual(candidate.prebuild!.strategy);
    expect(checkout(deploy.prebuild!.steps)).toEqual(
      checkout(candidate.prebuild!.steps),
    );
    // Exactly when `build` runs, which waits for it.
    expect(deploy.prebuild!.if).toBe(deploy.build!.if);
  });

  it.each([
    ["deploy.yml", deploy],
    ["candidate-image.yml", candidate],
  ])(
    "%s waits for the prebuilds and binds each before the images are built",
    (_name, jobsOf) => {
      const images = jobsOf.build!.steps.find((s) => s.id === "images")!;
      const run = images.run!;
      const order = [
        "vite-warm",
        `await-prebuilds.mjs --count ${PARTS.length}`,
        '"${prebuilt[@]}"',
      ].map((s) => run.indexOf(s));
      expect(order.every((at, i) => at > (order[i - 1] ?? 0))).toBe(true);
      expect(run).toContain(`for part in ${PARTS.join(" ")}; do`);
      expect(images.env).toHaveProperty("GH_TOKEN");
    },
  );

  it("gives main tags of its own, which the build reads", () => {
    const prebuild = deploy.prebuild!.steps.find(
      (s) => s.env?.PR_CACHE_PREFIX,
    )!;
    const images = deploy.build!.steps.find((s) => s.id === "images")!;
    expect(prebuild.env!.PR_PREBUILT_TREE).toBe("main-${{ github.sha }}");
    expect(images.env!.PR_PREBUILT_TREE).toBe(prebuild.env!.PR_PREBUILT_TREE);
    expect(prebuild.env!.PR_CACHE_PREFIX).toBe("cache-main");
  });

  it.runIf(spawnSync("docker", ["buildx", "version"]).status === 0)(
    "reads the merged pull request’s caches and writes only main’s",
    () => {
      const bake = (from: string) => {
        const result = spawnSync('docker', ['buildx', 'bake', '-f', 'docker-bake.hcl', '--print', 'prebuild-rust-client'], { cwd: root, encoding: 'utf8', env: { ...process.env, PR_CACHE_PREFIX: 'cache-main', PR_PREBUILT_TREE: 'main-x', PREBUILD_CACHE_FROM: from } }); // prettier-ignore
        const { target } = JSON.parse(result.stdout);
        return JSON.stringify(target["prebuild-rust-client"]);
      };
      expect(bake("cache-pr-7")).toContain(":cache-main-rust-client");
      expect(bake("cache-pr-7").match(/cache-pr-7-rust-client/g)).toHaveLength(
        1,
      );
      expect(bake("")).not.toMatch(/app:-rust-client|cache-pr/);
    },
  );
});
