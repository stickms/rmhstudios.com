import { apiRoute } from "@/lib/api/route.server";
import { implement } from "@/lib/api/implement.server";
import { isLadderAdmin } from "@/lib/rmhladder/server/admin.server";
import {
  ladderCompaniesApi,
  ladderCompanyActionApi,
} from "@/lib/rmhladder/manage.contract";
import {
  doCompanyActionSchema,
  fetchCompaniesSchema,
} from "@/lib/rmhladder/server-fn-schemas.server";
import {
  changeCompany,
  loadCompanies,
} from "@/lib/rmhladder/server/manage.server";

const forbidden = () => Response.json({ error: "Forbidden" }, { status: 403 });

export const route = apiRoute("/api/rmhladder/companies", {
  GET: implement(
    ladderCompaniesApi,
    { auth: "admin", rateLimit: "read", query: fetchCompaniesSchema },
    async ({ userId, query }) =>
      (await isLadderAdmin(userId))
        ? Response.json(await loadCompanies(userId, query.q))
        : forbidden(),
  ),
  POST: implement(
    ladderCompanyActionApi,
    { auth: "admin", rateLimit: "write", body: doCompanyActionSchema },
    async ({ userId, body }) =>
      (await isLadderAdmin(userId))
        ? Response.json(await changeCompany(userId, body))
        : forbidden(),
  ),
});
