import { describe, expect, it } from "vitest";
import { dataSaverWarning } from "./components/AddDialog";

const MIB = 1024 * 1024;
const prefs = { enabled: true, dailyMb: 1000, monthlyMb: 0, warnAboveMb: 500, singleOnSlow: true };

describe("dataSaverWarning", () => {
  it("warns about large files and files over the remaining cap", () => {
    expect(dataSaverWarning(100 * MIB, prefs, { today: 0, month: 0 })).toBeNull();
    expect(dataSaverWarning(600 * MIB, prefs, { today: 0, month: 0 })).toBe("large");
    expect(dataSaverWarning(300 * MIB, prefs, { today: 800 * MIB, month: 0 })).toBe("overCap");
  });
  it("is silent when off or the size is unknown", () => {
    expect(dataSaverWarning(10_000 * MIB, { ...prefs, enabled: false }, { today: 0, month: 0 })).toBeNull();
    expect(dataSaverWarning(null, prefs, { today: 0, month: 0 })).toBeNull();
  });
});
