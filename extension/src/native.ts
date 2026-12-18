// Talking to the Ráfaga app through the native messaging host.

export const HOST = "app.rafaga.host";

export interface HostResponse {
  ok: boolean;
  id?: number;
  version?: string;
  error?: string;
}

export type Status = { state: "connected"; version: string } | { state: "notRunning" } | { state: "notInstalled" } | { state: "error"; message: string };

export interface AddRequest {
  url: string;
  fileName?: string;
  referer?: string;
  userAgent?: string;
  cookies?: string;
}

/** Sends one request; host or app problems come back as `ok: false`. */
export async function send(cmd: Record<string, unknown>): Promise<HostResponse> {
  try {
    return (await chrome.runtime.sendNativeMessage(HOST, { v: 1, ...cmd })) as HostResponse;
  } catch (e) {
    // "Specified native messaging host not found." etc.
    return { ok: false, error: `hostError: ${e instanceof Error ? e.message : String(e)}` };
  }
}

export function classify(r: HostResponse): Status {
  if (r.ok) return { state: "connected", version: r.version ?? "?" };
  const err = r.error ?? "";
  if (err.startsWith("appNotRunning")) return { state: "notRunning" };
  if (err.startsWith("hostError") && /not found|forbidden|access/i.test(err)) return { state: "notInstalled" };
  return { state: "error", message: err };
}

export const ping = () => send({ cmd: "ping" });
export const show = () => send({ cmd: "show" });
export const add = (req: AddRequest) => send({ cmd: "add", ...req });
