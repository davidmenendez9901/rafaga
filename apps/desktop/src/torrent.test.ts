import { describe, expect, it } from "vitest";
import { magnetSource } from "./api";
import { onlyFiles, selectedSize } from "./components/TorrentDialog";
import { matches } from "./App";
import type { DownloadView } from "./api";

describe("torrents", () => {
  it("recognizes magnet links only", () => {
    expect(magnetSource(" magnet:?xt=urn:btih:abc ")).toEqual({ kind: "magnet", uri: "magnet:?xt=urn:btih:abc" });
    expect(magnetSource("MAGNET:?xt=urn:btih:abc")?.kind).toBe("magnet");
    expect(magnetSource("https://example.com/a.torrent")).toBeNull();
    expect(magnetSource("magnet:")).toBeNull();
  });

  it("sends no file list when everything is selected", () => {
    expect(onlyFiles([true, true, true])).toBeNull();
    expect(onlyFiles([true, false, true])).toEqual([0, 2]);
    expect(onlyFiles([false, false])).toEqual([]);
  });

  it("sums the selected sizes", () => {
    const p = { infoHash: "x", name: "pack", totalSize: 6, files: [{ path: "a", size: 1 }, { path: "b", size: 2 }, { path: "c", size: 3 }] };
    expect(selectedSize(p, [true, false, true])).toBe(4);
  });

  it("filters torrents in the sidebar", () => {
    const d = { kind: "torrent", status: "paused" } as DownloadView;
    expect(matches(d, "torrents")).toBe(true);
    expect(matches({ ...d, kind: "http" }, "torrents")).toBe(false);
  });
});
