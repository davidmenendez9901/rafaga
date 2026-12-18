import { describe, expect, it } from "vitest";
import { DEFAULT_PREFS, addRequest, cookieHeader, extOf, filterLinks, isMagnet, parseList, shouldCapture, siteMatches } from "./rules";

const MB = 1024 * 1024;

describe("shouldCapture", () => {
  const p = DEFAULT_PREFS;
  it("captures known types above the size limit", () => {
    expect(shouldCapture({ url: "https://a.com/f.zip", totalBytes: 5 * MB }, p)).toBe(true);
    expect(shouldCapture({ url: "https://a.com/dl?id=1", filename: "/Users/x/Downloads/movie.MKV", totalBytes: 5 * MB }, p)).toBe(true);
  });
  it("captures when the size is unknown", () => {
    expect(shouldCapture({ url: "https://a.com/f.iso", totalBytes: -1 }, p)).toBe(true);
  });
  it("skips small files, other types, non-http and disabled", () => {
    expect(shouldCapture({ url: "https://a.com/f.zip", totalBytes: 10 }, p)).toBe(false);
    expect(shouldCapture({ url: "https://a.com/page.html", totalBytes: 5 * MB }, p)).toBe(false);
    expect(shouldCapture({ url: "blob:https://a.com/123", filename: "x.zip" }, p)).toBe(false);
    expect(shouldCapture({ url: "data:application/zip;base64,AA", filename: "x.zip" }, p)).toBe(false);
    expect(shouldCapture({ url: "https://a.com/f.zip" }, { ...p, enabled: false })).toBe(false);
  });
  it("any type when the list is empty", () => {
    expect(shouldCapture({ url: "https://a.com/x.weird", totalBytes: 2 * MB }, { ...p, fileTypes: [] })).toBe(true);
  });
  it("deny wins, allow restricts", () => {
    const d = { url: "https://cdn.example.com/f.zip", referrer: "https://www.site.org/", totalBytes: 5 * MB };
    expect(shouldCapture(d, { ...p, denySites: ["example.com"] })).toBe(false);
    expect(shouldCapture(d, { ...p, denySites: ["site.org"] })).toBe(false);
    expect(shouldCapture(d, { ...p, allowSites: ["other.net"] })).toBe(false);
    expect(shouldCapture(d, { ...p, allowSites: ["site.org"] })).toBe(true);
  });
});

describe("helpers", () => {
  it("siteMatches", () => {
    expect(siteMatches("a.example.com", "example.com")).toBe(true);
    expect(siteMatches("example.com", "*.example.com")).toBe(true);
    expect(siteMatches("badexample.com", "example.com")).toBe(false);
    expect(siteMatches("example.com", "https://example.com/path")).toBe(true);
    expect(siteMatches("example.com", " ")).toBe(false);
  });
  it("extOf", () => {
    expect(extOf("https://a.com/dir/file.tar.gz?x=1")).toBe("gz");
    expect(extOf("https://a.com/caf%C3%A9.PDF")).toBe("pdf");
    expect(extOf("C:\\Users\\x\\a.exe")).toBe("exe");
    expect(extOf(".bashrc")).toBe("");
    expect(extOf("https://a.com/")).toBe("");
  });
  it("cookieHeader", () => {
    expect(cookieHeader([{ name: "a", value: "1" }, { name: "b", value: "2" }])).toBe("a=1; b=2");
    expect(cookieHeader([])).toBeUndefined();
  });
  it("filterLinks", () => {
    const links = [
      { url: "https://a.com/1.zip", text: "Linux build" },
      { url: "https://a.com/1.zip", text: "dup" },
      { url: "https://a.com/2.exe", text: "Windows build" },
      { url: "javascript:void(0)", text: "x" },
      { url: "https://a.com/about", text: "About" },
    ];
    expect(filterLinks(links, "", []).length).toBe(3);
    expect(filterLinks(links, "build", []).map((l) => l.url)).toEqual(["https://a.com/1.zip", "https://a.com/2.exe"]);
    expect(filterLinks(links, "", ["zip"]).map((l) => l.url)).toEqual(["https://a.com/1.zip"]);
  });
  it("parseList", () => {
    expect(parseList(" .ZIP, rar\nexe ")).toEqual(["zip", "rar", "exe"]);
  });
});

describe("isMagnet", () => {
  it("accepts magnet links only", () => {
    expect(isMagnet("magnet:?xt=urn:btih:abc")).toBe(true);
    expect(isMagnet("MAGNET:?xt=urn:btih:abc")).toBe(true);
    expect(isMagnet("https://example.com/x.torrent")).toBe(false);
    expect(isMagnet("magnetic:?x")).toBe(false);
  });
});

describe("addRequest", () => {
  const opts = { referer: "https://site.com/p", fileName: "a.iso", userAgent: "UA", cookies: "s=1" };
  it("sends the browser session with http links", () => {
    expect(addRequest("https://site.com/a.iso", opts)).toEqual({ url: "https://site.com/a.iso", ...opts });
  });
  it("sends nothing but the link for magnets", () => {
    expect(addRequest("magnet:?xt=urn:btih:abc", opts)).toEqual({ url: "magnet:?xt=urn:btih:abc" });
  });
  it("drops non-http referers", () => {
    expect(addRequest("https://a.com/x", { referer: "file:///etc" }).referer).toBeUndefined();
  });
});
