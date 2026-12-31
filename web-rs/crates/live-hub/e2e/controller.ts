import { compare, seedPeople, type Client } from "./harness";
import { tidy } from "./tidy";

await compare("controller", seedPeople, async (connect) => {
  const c: Record<string, Client> = {};
  for (const n of ["host", "a", "b", "d", "e", "f"]) c[n] = await connect(n === "host" ? "alice" : null);
  await c.host.emit("controller:host");
  const { code } = c.host.heard[0][1] as { code: string };
  await c.a.emit("controller:join", { code: "nope00" });
  for (const n of ["a", "b", "d", "e", "f"]) await c[n].emit("controller:join", { code: code.toLowerCase() });
  await c.a.emit("controller:input", { b: "up", down: true });
  await c.a.emit("controller:input", { b: "x", down: true });
  await c.a.emit("controller:input", { b: "a", down: 1 });
  await c.f.emit("controller:input", { b: "a", down: true });
  await c.a.emit("controller:join", { code });
  await c.b.emit("controller:leave");
  c.d.socket.close();
  await c.e.emit("controller:leave");
  await c.host.emit("controller:host");
  await c.a.emit("controller:input", { b: "up", down: true });
  for (let i = 0; i < 12; i++) c.f.socket.emit("controller:host");
  await c.f.emit("noop");
  return tidy(c);
});
