import { apiRoute } from "@/lib/api/route.server";
import { implement } from "@/lib/api/implement.server";
import { db } from "@/lib/db.server";
import {
  ladderAlertsApi,
  ladderMarkReadApi,
} from "@/lib/rmhladder/manage.contract";
import { markReadSchema } from "@/lib/rmhladder/server-fn-schemas.server";
import { markAlertsRead, type ActionsDb } from "@/lib/rmhladder/server/actions";
import { listAlerts, type QueriesDb } from "@/lib/rmhladder/server/queries";

const queriesDb = db as unknown as QueriesDb;
const actionsDb = db as unknown as ActionsDb & {
  ladderAlertEvent: {
    updateMany(args: Record<string, unknown>): Promise<unknown>;
  };
};

export const route = apiRoute("/api/rmhladder/alerts", {
  GET: implement(ladderAlertsApi, { rateLimit: "read" }, async ({ userId }) =>
    Response.json({ alerts: await listAlerts(queriesDb, userId) }),
  ),
  POST: implement(
    ladderMarkReadApi,
    { rateLimit: "write", body: markReadSchema },
    async ({ userId, body }) =>
      Response.json(await markAlertsRead(actionsDb, userId, body.alertId)),
  ),
});
