/** Takes out of what was heard the ids, codes, times and tokens that differ from run to run. */
export function plain(value: unknown): unknown {
  const seen: Record<string, string[]> = {};
  const nth = (kind: string, v: string) => {
    const list = (seen[kind] ??= []);
    if (!list.includes(v)) list.push(v);
    return `${kind}${list.indexOf(v)}`;
  };
  return JSON.parse(JSON.stringify(value), (key, v) => {
    if (typeof v !== "string") return v;
    if (v.startsWith("pty_")) return nth("party", v);
    if ((key === "roomId" || key === "code") && /^[A-HJ-NP-Z2-9]{4,8}$/.test(v)) return nth("room", v);
    if (key === "token" && v.includes(".")) {
      const { exp, partyId, roomId, ...rest } = JSON.parse(Buffer.from(v.split(".")[0]!, "base64url").toString());
      return { ...rest, exp: exp > Date.now() - 60_000, party: partyId.startsWith("pty_") ? "a party" : partyId };
    }
    return v;
  });
}
