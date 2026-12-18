import { describe, expect, it } from "vitest";
import { isTelegramLink } from "./api";

describe("isTelegramLink", () => {
  it("matches message links the core parser accepts", () => {
    for (const s of [
      "https://t.me/durov/123",
      "t.me/durov/123?single",
      "https://www.telegram.me/durov/5",
      "http://telegram.dog/durov/5/",
      "https://t.me/somegroup/10/77",
      "https://t.me/c/1234567890/42",
      "tg://resolve?domain=durov&post=9",
      "tg://privatepost?channel=55&post=3",
    ]) {
      expect(isTelegramLink(s), s).toBe(true);
    }
  });

  it("leaves other links alone", () => {
    for (const s of [
      "https://t.me/durov",
      "https://t.me/+AbCdEf",
      "https://example.com/t.me/durov/1",
      "https://t.me.evil.example/durov/1",
      "https://example.com/file.zip",
      "magnet:?xt=urn:btih:00",
    ]) {
      expect(isTelegramLink(s), s).toBe(false);
    }
  });
});
