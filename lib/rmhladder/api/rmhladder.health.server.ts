import { apiRoute } from "@/lib/api/route.server";
import { implement } from "@/lib/api/implement.server";
import { isLadderAdmin } from "@/lib/rmhladder/server/admin.server";
import { ladderHealthApi } from "@/lib/rmhladder/manage.contract";
import { loadHealth } from "@/lib/rmhladder/server/manage.server";

export const route = apiRoute("/api/rmhladder/health", {
  GET: implement(
    ladderHealthApi,
    { auth: "admin", rateLimit: "read" },
    async ({ userId }) =>
      (await isLadderAdmin(userId))
        ? Response.json(await loadHealth(userId))
        : Response.json({ error: "Forbidden" }, { status: 403 }),
  ),
});
