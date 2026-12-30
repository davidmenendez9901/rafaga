import { describe, expect, it } from "vitest";
import { magnetSource } from "./api";
import { onlyFiles, selectedSize } from "./components/TorrentDialog";
import { matches } from "./App";
import { changes, groupFiles, isComplete } from "./components/TorrentFiles";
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

describe("torrent files", () => {
  const f = (index: number, path: string, size = 10, done = 0, selected = true) => ({ index, path, size, done, selected });

  it("groups by top folder in natural order, root files first", () => {
    const groups = groupFiles([
      f(0, "Season 10/E2.mkv"),
      f(1, "Season 2/E10.mkv"),
      f(2, "Season 2/E9.mkv"),
      f(3, "README.txt"),
      f(4, "Season 2/Extras/a.mkv"),
    ]);
    expect(groups.map((g) => g.name)).toEqual(["", "Season 2", "Season 10"]);
    expect(groups[0].files[0].label).toBe("README.txt");
    expect(groups[1].files.map((x) => x.label)).toEqual(["E9.mkv", "E10.mkv", "Extras/a.mkv"]);
  });

  it("counts changes against the saved selection", () => {
    const files = [f(0, "a"), f(1, "b", 10, 0, false), f(2, "c")];
    expect(changes(files, new Set([0, 2]))).toBe(0);
    expect(changes(files, new Set([0, 1]))).toBe(2);
  });

  it("treats empty and finished files as complete", () => {
    expect(isComplete(f(0, "a", 0, 0))).toBe(true);
    expect(isComplete(f(0, "a", 10, 10))).toBe(true);
    expect(isComplete(f(0, "a", 10, 9))).toBe(false);
  });
});
