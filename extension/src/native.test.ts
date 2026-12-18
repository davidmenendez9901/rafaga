import { describe, expect, it } from "vitest";
import { classify } from "./native";

describe("classify", () => {
  it("maps host replies to states", () => {
    expect(classify({ ok: true, version: "0.1.0" })).toEqual({ state: "connected", version: "0.1.0" });
    expect(classify({ ok: false, error: "appNotRunning: refused" }).state).toBe("notRunning");
    expect(classify({ ok: false, error: "hostError: Specified native messaging host not found." }).state).toBe("notInstalled");
    expect(classify({ ok: false, error: "boom" })).toEqual({ state: "error", message: "boom" });
  });
});
