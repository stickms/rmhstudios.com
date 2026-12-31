/** A community of a domain's own: `member` runs it, `other` and `banned` belong to it, `admin` (the site's) does not. */
import type { World } from "./cases";
import { put } from "./rows";

export const clubId = ({ ids }: World, name: string) =>
  `c${ids.member.toLowerCase().replace(/[^0-9a-z]/g, "")}${name}`;

export const clubSlug = (world: World, name: string) =>
  `${clubId(world, name)}-s`;

/** `<name>` is open to all, `<name>shut` is private. */
export async function club(world: World, name: string) {
  const { db, ids } = world;
  for (const which of [name, `${name}shut`]) {
    const id = clubId(world, which);
    await put(db, "community", [
      {
        id,
        slug: clubSlug(world, which),
        name: `Club ${which}`,
        createdById: ids.member,
        isPrivate: which !== name,
      },
    ]);
    await put(
      db,
      "community_member",
      (
        [
          [ids.member, "ADMIN"],
          [ids.other, "MEMBER"],
          [ids.banned, "MEMBER"],
        ] as const
      ).map(([userId, role]) => ({
        id: clubId(world, `${which}-${userId}`),
        communityId: id,
        userId,
        role,
      })),
    );
  }
}
