import { apiRoute } from "@/lib/api/route.server";
import { implement } from "@/lib/api/implement.server";
import { ladderKeywordApi } from "@/lib/rmhladder/manage.contract";
import { doKeywordSchema } from "@/lib/rmhladder/server-fn-schemas.server";
import { changeKeyword } from "@/lib/rmhladder/server/manage.server";

export const route = apiRoute("/api/rmhladder/settings/keywords", {
  POST: implement(
    ladderKeywordApi,
    { rateLimit: "write", body: doKeywordSchema },
    async ({ userId, body }) =>
      Response.json(await changeKeyword(userId, body)),
  ),
});
