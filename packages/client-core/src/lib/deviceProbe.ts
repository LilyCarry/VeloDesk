import { SavedDevice } from "./types";

export interface DeviceProbeState {
  status: "checking" | "online" | "offline";
  rttMs?: number;
  monitorCount?: number;
  os?: string;
  hostName?: string;
  checkedAt: number;
}

interface HealthPayload {
  os?: unknown;
  host_name?: unknown;
  monitors?: unknown;
}

interface RelayDeviceEntry {
  device_id?: unknown;
  os?: unknown;
  host_name?: unknown;
  monitors?: unknown;
}

function buildHttpEndpoint(
  rawAddr: string,
  path: string,
  defaultPort?: string,
): string | null {
  const trimmed = rawAddr.trim();
  if (!trimmed) return null;

  const hasScheme = /^(https?|wss?):\/\//i.test(trimmed);
  const normalized = trimmed
    .replace(/^wss:\/\//i, "https://")
    .replace(/^ws:\/\//i, "http://");
  const candidate = hasScheme ? normalized : `http://${normalized}`;

  try {
    const url = new URL(candidate);
    if (!hasScheme && !url.port && defaultPort) {
      url.port = defaultPort;
    }
    return `${url.origin}${path}`;
  } catch {
    return null;
  }
}

export function buildHealthUrl(directAddr: string): string | null {
  return buildHttpEndpoint(directAddr, "/health", "19770");
}

export function buildRelayDevicesUrl(relayUrl: string): string | null {
  return buildHttpEndpoint(relayUrl, "/api/devices", "19780");
}

async function fetchJsonWithTimeout<T>(
  url: string,
  timeoutMs: number,
): Promise<{ data: T; rttMs: number }> {
  const controller = new AbortController();
  const timer = globalThis.setTimeout(() => controller.abort(), timeoutMs);
  const start = performance.now();

  try {
    const response = await fetch(url, {
      method: "GET",
      mode: "cors",
      cache: "no-store",
      signal: controller.signal,
    });
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    const data = (await response.json()) as T;
    const rttMs = Math.max(1, Math.round(performance.now() - start));
    return { data, rttMs };
  } finally {
    globalThis.clearTimeout(timer);
  }
}

export async function probeDevice(
  dev: SavedDevice,
  timeoutMs = 2000,
): Promise<DeviceProbeState> {
  const directAddr = dev.direct_addr.trim();
  if (directAddr) {
    const healthUrl = buildHealthUrl(directAddr);
    if (!healthUrl) {
      return { status: "offline", checkedAt: Date.now() };
    }
    try {
      const { data, rttMs } = await fetchJsonWithTimeout<HealthPayload>(
        healthUrl,
        timeoutMs,
      );
      if (!data || typeof data !== "object") {
        return { status: "offline", checkedAt: Date.now() };
      }
      return {
        status: "online",
        rttMs,
        monitorCount: Array.isArray(data.monitors) ? data.monitors.length : undefined,
        os: typeof data.os === "string" ? data.os : undefined,
        hostName: typeof data.host_name === "string" ? data.host_name : undefined,
        checkedAt: Date.now(),
      };
    } catch {
      return { status: "offline", checkedAt: Date.now() };
    }
  }

  const relayUrl = dev.relay_url?.trim() || "";
  const cleanDeviceId = dev.device_id.replace(/\s+/g, "");
  if (relayUrl && cleanDeviceId) {
    const devicesUrl = buildRelayDevicesUrl(relayUrl);
    if (!devicesUrl) {
      return { status: "offline", checkedAt: Date.now() };
    }
    try {
      const { data, rttMs } = await fetchJsonWithTimeout<RelayDeviceEntry[]>(
        devicesUrl,
        timeoutMs,
      );
      if (!Array.isArray(data)) {
        return { status: "offline", checkedAt: Date.now() };
      }
      const match = data.find(
        (item) =>
          typeof item?.device_id === "string" &&
          item.device_id.replace(/\s+/g, "") === cleanDeviceId,
      );
      if (!match) {
        return { status: "offline", checkedAt: Date.now() };
      }
      return {
        status: "online",
        rttMs,
        monitorCount: Array.isArray(match.monitors) ? match.monitors.length : undefined,
        os: typeof match.os === "string" ? match.os : undefined,
        hostName: typeof match.host_name === "string" ? match.host_name : undefined,
        checkedAt: Date.now(),
      };
    } catch {
      return { status: "offline", checkedAt: Date.now() };
    }
  }

  return { status: "offline", checkedAt: Date.now() };
}

export async function probeAllDevices(
  devices: SavedDevice[],
  timeoutMs = 2000,
): Promise<Record<string, DeviceProbeState>> {
  if (devices.length === 0) {
    return {};
  }
  const entries = await Promise.all(
    devices.map(async (dev) => {
      const state = await probeDevice(dev, timeoutMs);
      return [dev.id, state] as const;
    }),
  );
  return Object.fromEntries(entries);
}
