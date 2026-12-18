import { describe, expect, it } from "vitest";
import { formatBytes, formatEta, formatSpeed, percent } from "./format";

describe("format", () => {
  it("bytes", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(5 * 1024 * 1024)).toBe("5.0 MB");
    expect(formatBytes(150 * 1024 * 1024)).toBe("150 MB");
    expect(formatBytes(null)).toBe("—");
  });
  it("speed", () => {
    expect(formatSpeed(2048)).toBe("2.0 KB/s");
    expect(formatSpeed(0)).toBe("—");
  });
  it("eta", () => {
    expect(formatEta(100, 10)).toBe("10s");
    expect(formatEta(1000, 10)).toBe("1m 40s");
    expect(formatEta(36000, 10)).toBe("1h 00m");
    expect(formatEta(null, 10)).toBe("—");
    expect(formatEta(10, 0)).toBe("—");
  });
  it("percent", () => {
    expect(percent(50, 200)).toBe(25);
    expect(percent(5, null)).toBeNull();
  });
});
