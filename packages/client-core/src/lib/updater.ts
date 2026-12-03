import { getAndroidAppVersion, isAndroidNativeEnv } from "./platformBridge";

export const GITHUB_REPO = "LilyCarry/VeloDesk";
export const GITHUB_RELEASES_LATEST_API = `https://api.github.com/repos/${GITHUB_REPO}/releases/latest`;
export const GITHUB_RELEASES_PAGE = `https://github.com/${GITHUB_REPO}/releases`;
export const APP_VERSION = "0.1.0";

const MIRROR_STORAGE_KEY = "velodesk_update_mirror";

export type UpdateTargetPlatform = "android" | "windows" | "linux" | "macos" | "other";

export interface GitHubReleaseAsset {
  name: string;
  browser_download_url: string;
  size: number;
  content_type?: string;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  tagName: string;
  publishedAt: string;
  changelog: string;
  htmlUrl: string;
  updateAvailable: boolean;
  asset: GitHubReleaseAsset | null;
  downloadUrl: string | null;
  checkedAt: number;
}

export interface UpdateProgressEvent {
  status: "downloading" | "installing" | "error" | "idle";
  percent: number;
  message: string;
}

export function getCurrentAppVersion(): string {
  const androidVersion = getAndroidAppVersion();
  if (androidVersion) {
    return androidVersion;
  }
  return APP_VERSION;
}

export function loadUpdateMirror(): string {
  if (isAndroidNativeEnv()) {
    try {
      const nativeVal = window.VeloAndroid?.loadStorage(MIRROR_STORAGE_KEY);
      if (nativeVal && nativeVal.trim().length > 0) {
        return nativeVal.trim();
      }
    } catch {
      // fall through
    }
  }
  try {
    return (localStorage.getItem(MIRROR_STORAGE_KEY) || "").trim();
  } catch {
    return "";
  }
}

export function saveUpdateMirror(prefix: string): string {
  const normalized = prefix.trim();
  if (isAndroidNativeEnv()) {
    try {
      window.VeloAndroid?.saveStorage(MIRROR_STORAGE_KEY, normalized);
    } catch {
      // ignore
    }
  }
  try {
    if (normalized) {
      localStorage.setItem(MIRROR_STORAGE_KEY, normalized);
    } else {
      localStorage.removeItem(MIRROR_STORAGE_KEY);
    }
  } catch {
    // ignore
  }
  return normalized;
}

export function normalizeMirrorPrefix(prefix?: string): string {
  const trimmed = (prefix ?? "").trim();
  if (!trimmed) return "";
  if (!/^https?:\/\//i.test(trimmed)) {
    return `https://${trimmed.replace(/\/+$/, "")}/`;
  }
  return `${trimmed.replace(/\/+$/, "")}/`;
}

export function applyMirrorPrefix(targetUrl: string, mirrorPrefix?: string): string {
  const prefix = normalizeMirrorPrefix(mirrorPrefix);
  if (!prefix) return targetUrl;
  if (targetUrl.startsWith(prefix)) return targetUrl;
  return `${prefix}${targetUrl}`;
}

interface ParsedSemver {
  parts: [number, number, number];
  prerelease: string;
}

function parseSemver(raw: string): ParsedSemver | null {
  const cleaned = raw.trim().replace(/^[vV]/, "").split("+")[0];
  if (!cleaned) return null;
  const dashIdx = cleaned.indexOf("-");
  const core = dashIdx >= 0 ? cleaned.slice(0, dashIdx) : cleaned;
  const prerelease = dashIdx >= 0 ? cleaned.slice(dashIdx + 1) : "";
  const segments = core.split(".");
  if (segments.length === 0) return null;

  const nums: [number, number, number] = [0, 0, 0];
  for (let i = 0; i < 3; i++) {
    const seg = segments[i];
    if (seg === undefined) continue;
    if (!/^\d+$/.test(seg)) return null;
    nums[i] = Number(seg);
  }
  return { parts: nums, prerelease };
}

export function isNewerVersion(current: string, latest: string): boolean {
  const cur = parseSemver(current);
  const nxt = parseSemver(latest);
  if (!cur || !nxt) {
    return latest.trim().replace(/^[vV]/, "") !== current.trim().replace(/^[vV]/, "");
  }
  for (let i = 0; i < 3; i++) {
    if (nxt.parts[i] > cur.parts[i]) return true;
    if (nxt.parts[i] < cur.parts[i]) return false;
  }
  if (cur.prerelease && !nxt.prerelease) return true;
  if (!cur.prerelease && nxt.prerelease) return false;
  if (cur.prerelease && nxt.prerelease) {
    return nxt.prerelease > cur.prerelease;
  }
  return false;
}

export function detectClientUpdatePlatform(): UpdateTargetPlatform {
  if (isAndroidNativeEnv()) return "android";
  if (typeof window !== "undefined") {
    const params = new URLSearchParams(window.location.search);
    if (params.get("platform") === "android") return "android";
  }
  if (typeof navigator !== "undefined") {
    const ua = `${navigator.userAgent} ${navigator.platform}`.toLowerCase();
    if (ua.includes("android")) return "android";
    if (ua.includes("win")) return "windows";
    if (ua.includes("linux")) return "linux";
    if (ua.includes("mac")) return "macos";
  }
  return "windows";
}

export function pickMatchingAsset(
  assets: GitHubReleaseAsset[],
  platform: UpdateTargetPlatform = detectClientUpdatePlatform(),
): GitHubReleaseAsset | null {
  if (!Array.isArray(assets) || assets.length === 0) return null;

  const byLowerName = (pred: (lower: string) => boolean) =>
    assets.find((a) => pred(a.name.toLowerCase())) || null;

  if (platform === "android") {
    return byLowerName((n) => n.endsWith(".apk"));
  }
  if (platform === "linux") {
    return (
      byLowerName((n) => n.endsWith(".appimage")) ||
      byLowerName((n) => n.endsWith(".deb")) ||
      byLowerName((n) => n.includes("linux") && (n.endsWith(".tar.gz") || !n.includes(".")))
    );
  }
  if (platform === "windows") {
    return (
      byLowerName((n) => n.includes("native") && n.endsWith(".exe")) ||
      byLowerName((n) => n.endsWith(".exe")) ||
      byLowerName((n) => n.endsWith(".msi"))
    );
  }
  if (platform === "macos") {
    return byLowerName((n) => n.endsWith(".dmg")) || byLowerName((n) => n.endsWith(".app.tar.gz"));
  }
  return assets[0] || null;
}

export async function checkForUpdates(
  mirrorPrefix?: string,
  timeoutMs = 10000,
): Promise<UpdateCheckResult> {
  const currentVersion = getCurrentAppVersion();
  const effectiveMirror = mirrorPrefix !== undefined ? mirrorPrefix : loadUpdateMirror();
  const requestUrl = applyMirrorPrefix(GITHUB_RELEASES_LATEST_API, effectiveMirror);

  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), timeoutMs);

  let resp: Response;
  try {
    resp = await fetch(requestUrl, {
      method: "GET",
      cache: "no-store",
      headers: {
        Accept: "application/vnd.github+json",
      },
      signal: controller.signal,
    });
  } catch (err) {
    if (err instanceof DOMException && err.name === "AbortError") {
      throw new Error("检查更新超时，请尝试填写国内加速镜像前缀后重试");
    }
    const detail = err instanceof Error ? err.message : String(err);
    throw new Error(`无法连接 GitHub Releases：${detail}`);
  } finally {
    window.clearTimeout(timer);
  }

  if (resp.status === 404) {
    throw new Error("仓库暂未发布公开 Release，请稍后再试或前往 Releases 页面查看");
  }
  if (resp.status === 403 || resp.status === 429) {
    throw new Error("GitHub API 请求频率受限，请稍后重试或配置镜像前缀");
  }
  if (!resp.ok) {
    throw new Error(`检查更新失败（HTTP ${resp.status}）`);
  }

  const data = (await resp.json()) as {
    tag_name?: string;
    published_at?: string;
    body?: string;
    html_url?: string;
    assets?: Array<{
      name?: string;
      browser_download_url?: string;
      size?: number;
      content_type?: string;
    }>;
  };

  const tagName = String(data.tag_name || "").trim();
  if (!tagName) {
    throw new Error("Release 数据缺少版本号 (tag_name)");
  }
  const latestVersion = tagName.replace(/^[vV]/, "");
  const assets: GitHubReleaseAsset[] = Array.isArray(data.assets)
    ? data.assets
        .filter((a) => Boolean(a?.name && a?.browser_download_url))
        .map((a) => ({
          name: String(a.name),
          browser_download_url: String(a.browser_download_url),
          size: Number(a.size || 0),
          content_type: a.content_type ? String(a.content_type) : undefined,
        }))
    : [];

  const matched = pickMatchingAsset(assets);
  const downloadUrl = matched
    ? applyMirrorPrefix(matched.browser_download_url, effectiveMirror)
    : null;

  return {
    currentVersion,
    latestVersion,
    tagName,
    publishedAt: String(data.published_at || ""),
    changelog: String(data.body || "").trim(),
    htmlUrl: String(data.html_url || GITHUB_RELEASES_PAGE),
    updateAvailable: isNewerVersion(currentVersion, tagName),
    asset: matched,
    downloadUrl,
    checkedAt: Date.now(),
  };
}

export function startAndroidApkUpdate(
  rawDownloadUrl: string,
  fileName: string,
  mirrorPrefix?: string,
): boolean {
  if (!isAndroidNativeEnv() || !window.VeloAndroid?.downloadAndInstallApk) {
    return false;
  }
  const effectiveMirror = mirrorPrefix !== undefined ? mirrorPrefix : loadUpdateMirror();
  const finalUrl = applyMirrorPrefix(rawDownloadUrl, effectiveMirror);
  window.VeloAndroid.downloadAndInstallApk(finalUrl, fileName || "VeloDesk-update.apk");
  return true;
}

export function onUpdateProgress(
  handler: (event: UpdateProgressEvent) => void,
): () => void {
  if (typeof window === "undefined") return () => {};
  const listener = (ev: Event) => {
    const custom = ev as CustomEvent<Partial<UpdateProgressEvent>>;
    const d = custom.detail || {};
    handler({
      status:
        d.status === "downloading" || d.status === "installing" || d.status === "error"
          ? d.status
          : "idle",
      percent: typeof d.percent === "number" ? d.percent : 0,
      message: typeof d.message === "string" ? d.message : "",
    });
  };
  window.addEventListener("velodesk:update-progress", listener);
  return () => window.removeEventListener("velodesk:update-progress", listener);
}
