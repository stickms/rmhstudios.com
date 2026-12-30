import type { Domain, World } from "./cases";
import { ago, put } from "./put";

const at = ({ ids }: World, name: string) => `${ids.member}-pe-${name}`;

/** Personas that are public, private and taken down, with a talk, as before a write. */
async function restore(world: World) {
  const { db, ids } = world;
  await db.query(`delete from ai_persona where id like $1`, [
    `${ids.member}-pe-%`,
  ]);
  const persona = (name: string, more: Record<string, unknown> = {}) => ({
    id: at(world, name),
    ownerId: ids.other,
    name: `Persona "${name}" é`,
    systemPrompt: "p",
    isPublic: true,
    updatedAt: ago(1),
    ...more,
  });
  await put(world, "ai_persona", [
    persona("public", { tagline: "t", emoji: "👍", chatCount: 3 }),
    persona("private", { isPublic: false }),
    persona("removed", { moderatedAt: ago(1) }),
    persona("mine", { ownerId: ids.member, isPublic: false }),
  ]);
  await put(
    world,
    "ai_persona_message",
    [ids.member, ids.member, ids.admin].map((userId, n) => ({
      id: at(world, `m${n}`),
      personaId: at(world, "public"),
      userId,
      role: n % 2 ? "assistant" : "user",
      content: `Line ${n}`,
      createdAt: ago(1, 3 - n),
    })),
  );
}

const each = (world: World) =>
  ["public", "private", "removed", "mine", "none"].map(
    (name) => `/api/personas/${at(world, name)}`,
  );

export const personas: Domain = {
  name: "personas",
  async seed(world) {
    await restore(world);
    return {};
  },
  cases: [
    { endpoint: "GET /api/personas/$id", before: restore, paths: each },
    {
      endpoint: "DELETE /api/personas/$id",
      before: restore,
      rows: (world) => [
        {
          text: `select id from ai_persona where id like $1 order by id`,
          values: [`${world.ids.member}-pe-%`],
        },
      ],
      paths: each,
    },
  ],
};
