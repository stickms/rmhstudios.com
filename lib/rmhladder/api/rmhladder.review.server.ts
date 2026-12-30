import { apiRoute } from "@/lib/api/route.server";
import { implement } from "@/lib/api/implement.server";
import { db } from "@/lib/db.server";
import { isLadderAdmin } from "@/lib/rmhladder/server/admin.server";
import {
  ladderResolveApi,
  ladderReviewApi,
} from "@/lib/rmhladder/manage.contract";
import {
  doResolveSchema,
  fetchTasksSchema,
} from "@/lib/rmhladder/server-fn-schemas.server";
import {
  resolveReviewTask,
  type ActionsDb,
} from "@/lib/rmhladder/server/actions";
import { loadReviewTasks } from "@/lib/rmhladder/server/manage.server";

const actionsDb = db as unknown as ActionsDb;
const forbidden = () => Response.json({ error: "Forbidden" }, { status: 403 });

export const route = apiRoute("/api/rmhladder/review", {
  GET: implement(
    ladderReviewApi,
    { auth: "admin", rateLimit: "read", query: fetchTasksSchema },
    async ({ userId, query }) =>
      (await isLadderAdmin(userId))
        ? Response.json(await loadReviewTasks(query.tab))
        : forbidden(),
  ),
  POST: implement(
    ladderResolveApi,
    { auth: "admin", rateLimit: "write", body: doResolveSchema },
    async ({ userId, body }) =>
      (await isLadderAdmin(userId))
        ? Response.json(
            await resolveReviewTask(
              actionsDb,
              userId,
              body.taskId,
              body.resolution,
            ),
          )
        : forbidden(),
  ),
});
