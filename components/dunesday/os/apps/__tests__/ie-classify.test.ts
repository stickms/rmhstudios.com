import { describe, expect, it } from "vitest";
import { classify } from "../IEApp";

const ORIGIN = "https://rmhstudios.com";

describe("Internet Explorer’s address bar", () => {
  it("frames a page of this site by its path", () => {
    expect(classify("https://rmhstudios.com/blog?a=1#b", ORIGIN)).toMatchObject(
      {
        kind: "site",
        path: "/blog?a=1#b",
      },
    );
  });

  it("never gives the frame a path that names another host", () => {
    for (const address of [
      "https://rmhstudios.com//evil.example",
      "https://rmhstudios.com/\\evil.example",
      "//rmhstudios.com//evil.example/x",
      "https://www.rmhstudios.com//evil.example",
    ]) {
      expect(classify(address, ORIGIN), address).toEqual({
        kind: "invalid",
        url: address,
      });
    }
  });
});
