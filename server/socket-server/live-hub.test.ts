/**
 * The Node hub's side of the Rust live hub: which requests it hands over, who may ask it about a party, and that it
 * hands nothing over without something to hand it to. What the two hubs say to a client is compared by
 * web-rs/crates/live-hub/e2e.ts.
 */
import type { IncomingMessage, ServerResponse } from "node:http";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  handlePartyMemberRequest,
  liveHubEnabled,
  wantsLiveHub,
} from "./live-hub";

afterEach(() => vi.unstubAllEnvs());

describe("wantsLiveHub", () => {
  it("takes only the socket requests that ask for it", () => {
    expect(
      wantsLiveHub("/socket/?hub=live&EIO=4&transport=polling", "/socket/"),
    ).toBe(true);
    expect(
      wantsLiveHub("/socket/?EIO=4&transport=websocket&hub=live", "/socket/"),
    ).toBe(true);
    for (const url of [
      "/socket/?EIO=4",
      "/socket/?hub=other",
      "/health?hub=live",
      "/internal/metrics?hub=live",
      undefined,
    ]) {
      expect(wantsLiveHub(url, "/socket/"), String(url)).toBe(false);
    }
  });
});

describe("liveHubEnabled", () => {
  it("is off by default, and without a hub to hand to", () => {
    vi.stubEnv("LIVE_HUB_RS", "");
    vi.stubEnv("LIVE_HUB_URL", "http://live:7006");
    expect(liveHubEnabled()).toBe(false);
    vi.stubEnv("LIVE_HUB_RS", "1");
    expect(liveHubEnabled()).toBe(true);
    vi.stubEnv("LIVE_HUB_URL", "");
    vi.stubEnv("LIVE_HUB_BIN", "/nowhere/rmh-live");
    expect(liveHubEnabled()).toBe(false);
  });
});

describe("handlePartyMemberRequest", () => {
  const ask = (url: string, secret?: string) => {
    const res = { writeHead: vi.fn(), end: vi.fn() };
    const req = {
      url,
      method: "GET",
      headers: secret ? { "x-internal-secret": secret } : {},
    };
    const isMember = vi.fn(
      (party: string, user: string) => party === "p" && user === "u",
    );
    const handled = handlePartyMemberRequest(
      req as unknown as IncomingMessage,
      res as unknown as ServerResponse,
      isMember,
    );
    return {
      handled,
      status: res.writeHead.mock.calls[0]?.[0],
      body: res.end.mock.calls[0]?.[0],
      isMember,
    };
  };

  it("answers only with the secret, and never when there is none", () => {
    vi.stubEnv("INTERNAL_API_SECRET", "");
    expect(ask("/internal/party-member?partyId=p&userId=u", "").status).toBe(
      403,
    );
    vi.stubEnv("INTERNAL_API_SECRET", "s3cret");
    for (const given of [undefined, "wrong"]) {
      const refused = ask("/internal/party-member?partyId=p&userId=u", given);
      expect(refused.status).toBe(403);
      expect(refused.isMember).not.toHaveBeenCalled();
    }
    expect(
      ask("/internal/party-member?partyId=p&userId=u", "s3cret").body,
    ).toBe('{"member":true}');
    expect(
      ask("/internal/party-member?partyId=p&userId=x", "s3cret").body,
    ).toBe('{"member":false}');
    expect(ask("/health").handled).toBe(false);
  });
});
