/**
 * The whole state of a world after a tick, as text that `tests/support/state.rs` writes the same way: the player,
 * every entity, the portals, the queue, what the host was told. Only a hash of it is kept; `DETAIL=<run>` (or
 * `all`) keeps the text, to see what differs.
 */
import type { SpWorld } from "../../../../lib/sp-game/world/sp-world";
import type { Vec3 } from "../../../../lib/tf2-game/core/vec";

const n = (v: number): string => String(v + 0);
const v3 = (v: Vec3): string => `${n(v.x)},${n(v.y)},${n(v.z)}`;
const b = (v: unknown): string => (v ? "1" : "0");

/** JSON with its keys sorted and without what is undefined. */
export function canonical(v: unknown): string {
  if (Array.isArray(v)) return `[${v.map(canonical).join(",")}]`;
  if (v && typeof v === "object")
    return `{${Object.entries(v)
      .filter(([, x]) => x !== undefined)
      .sort(([p], [q]) => (p < q ? -1 : 1))
      .map(([k, x]) => `${k}:${canonical(x)}`)
      .join(",")}}`;
  if (typeof v === "number") return Number.isFinite(v) ? n(v) : "null";
  return String(v);
}

/* eslint-disable @typescript-eslint/no-explicit-any */
export function stateText(w: SpWorld, events: readonly unknown[]): string {
  const p = w.player;
  const m = p.move;
  const out = [
    `# ${w.tickCount} ${n(w.curtime)}`,
    `player ${v3(m.origin)} ${v3(m.velocity)} ${v3(p.eyeAngles)} ${n(m.viewOffsetZ)} ${v3(m.punchAngle)} ${m.flags} ${m.groundEntity} ${m.moveType} ${n(m.maxSpeed)} ` +
      `${b(m.ducked)}${b(p.dead)}${b(p.hasSuit)}${b(p.sprinting)}${b(p.flashlight)} ${n(p.armor)} ${n(p.suitPower)} ${p.held ? p.held.id : -1} ${p.frozenBy} ${p.ladder ? p.ladder.id : -1} ` +
      (p.portalgun
        ? `${b(p.portalgun.canFire1)}${b(p.portalgun.canFire2)}${n(p.portalgun.nextFire)}`
        : "-"),
  ];
  w.forEachEntity((e: any) => {
    const a = e.anim;
    const anim = a
      ? `${a.sequence}/${n(a.startTime)}/${n(a.rate)}/${b(a.loop)}/${n(a.duration)}/${n(e.animCycle())}`
      : "-";
    const body = w.bodiesByEntity.get(e.id);
    let phys = "-";
    if (body && !body.removed) {
      const [o, q, l, t] = [
        body.getOrigin(z()),
        body.getQuat({ x: 0, y: 0, z: 0, w: 1 }),
        body.getVelocity(z()),
        body.getAngularVelocity(z()),
      ];
      phys = `${v3(o)}/${v3(q)},${n(q.w)}/${v3(l)}/${v3(t)}/${b(body.isSleeping())}${b(body.held)}/${body.membership}/${body.filter}`;
    }
    out.push(
      `${e.id} ${e.classname} "${e.targetname}" ${v3(e.origin)} ${v3(e.angles)} ${v3(e.velocity)} ${v3(e.mins)} ${v3(e.maxs)} ${n(e.health)} ${e.takeDamage} ${e.effects} ${e.solid} ${e.solidFlags} ` +
        `${b(e.isSolid())} ${n(e.skin)} ${n(e.body)} ${n(e.renderAlpha)} ${e.renderColor} ${n(e.nextThink)} ${e.parent} ${e.spawnflags} ${b(e.visualOn ?? true)} ${e.model} ${anim} ${phys} ${canonical(e.extra ?? null)}`,
    );
  });
  for (const s of w.portals.state()) out.push(`portal ${canonical({ ...s })}`);
  for (const q of (w.io as any).queue)
    out.push(
      `queue ${n(q.fireTime)} ${q.entity ? `#${q.entity.id}` : q.target} ${q.input} "${q.value}" ${q.activator?.id ?? "-"} ${q.caller?.id ?? "-"}`,
    );
  for (const [k, v] of [...w.globals].sort(([p], [q]) => (p < q ? -1 : 1)))
    out.push(`global ${k} ${n(v)}`);
  out.push(`view ${w.viewControl?.id ?? "-"} "${w.soundscape}"`);
  for (const e of events) out.push(`event ${canonical(e)}`);
  return out.join("\n");
}

const z = (): Vec3 => ({ x: 0, y: 0, z: 0 });

/** FNV-1a over the bytes. */
export function hashText(s: string): number {
  let h = 0x811c9dc5;
  for (const c of Buffer.from(s, "utf8")) h = Math.imul(h ^ c, 0x01000193);
  return h >>> 0;
}
