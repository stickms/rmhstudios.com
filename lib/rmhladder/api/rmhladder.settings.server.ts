import { apiRoute } from "@/lib/api/route.server";
import { implement } from "@/lib/api/implement.server";
import {
  ladderSettingsApi,
  ladderUpdatePrefsApi,
} from "@/lib/rmhladder/manage.contract";
import { doUpdatePrefsSchema } from "@/lib/rmhladder/server-fn-schemas.server";
import { loadSettings, savePrefs } from "@/lib/rmhladder/server/manage.server";
import type { PrefsPatch } from "@/lib/rmhladder/server/actions";

export const route = apiRoute("/api/rmhladder/settings", {
  GET: implement(ladderSettingsApi, { rateLimit: "read" }, async ({ userId }) =>
    Response.json(await loadSettings(userId)),
  ),
  PATCH: implement(
    ladderUpdatePrefsApi,
    { rateLimit: "write", body: doUpdatePrefsSchema },
    async ({ userId, body }) =>
      Response.json(await savePrefs(userId, body as PrefsPatch)),
  ),
});
