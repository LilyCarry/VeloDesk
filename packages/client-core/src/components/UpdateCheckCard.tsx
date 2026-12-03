import React, { useEffect, useState } from "react";
import {
  CheckCircle2,
  Download,
  ExternalLink,
  Loader2,
  RefreshCw,
  Sparkles,
  AlertCircle,
} from "lucide-react";
import { isAndroidNativeEnv } from "../lib/platformBridge";
import {
  checkForUpdates,
  getCurrentAppVersion,
  GITHUB_RELEASES_PAGE,
  loadUpdateMirror,
  onUpdateProgress,
  saveUpdateMirror,
  startAndroidApkUpdate,
  UpdateCheckResult,
  UpdateProgressEvent,
} from "../lib/updater";

export interface UpdateCheckCardProps {
  variant?: "light" | "dark";
}

function formatBytesMb(bytes: number): string {
  if (!bytes || bytes <= 0) return "";
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatPublishedDate(iso: string): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  });
}

export const UpdateCheckCard: React.FC<UpdateCheckCardProps> = ({
  variant = "dark",
}) => {
  const isLight = variant === "light";
  const isAndroidNative = isAndroidNativeEnv();
  const [currentVersion] = useState<string>(() => getCurrentAppVersion());
  const [mirrorUrl, setMirrorUrl] = useState<string>(() => loadUpdateMirror());
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<UpdateCheckResult | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [progress, setProgress] = useState<UpdateProgressEvent | null>(null);

  useEffect(() => {
    return onUpdateProgress((ev) => {
      setProgress(ev);
    });
  }, []);

  const handleMirrorChange = (val: string) => {
    setMirrorUrl(val);
    saveUpdateMirror(val);
  };

  const handleCheck = async () => {
    setChecking(true);
    setErrorMsg(null);
    saveUpdateMirror(mirrorUrl);
    try {
      const res = await checkForUpdates(mirrorUrl);
      setResult(res);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setChecking(false);
    }
  };

  const handleInstallAndroid = () => {
    if (!result?.asset) return;
    setProgress({
      status: "downloading",
      percent: 0,
      message: "正在准备下载安装包...",
    });
    const started = startAndroidApkUpdate(
      result.asset.browser_download_url,
      result.asset.name,
      mirrorUrl,
    );
    if (!started) {
      window.open(result.downloadUrl || result.htmlUrl, "_blank", "noopener,noreferrer");
    }
  };

  const downloading = progress?.status === "downloading";

  return (
    <div
      className={
        isLight
          ? "rounded-2xl bg-white p-4 shadow-[0_2px_10px_rgba(15,23,42,0.04)]"
          : "uu-card rounded-2xl p-4 sm:p-5"
      }
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <div
            className={`flex items-center gap-2 text-sm font-semibold ${
              isLight ? "text-[#111827]" : "text-white"
            }`}
          >
            <Sparkles
              className={`h-4 w-4 ${isLight ? "text-[#2979FF]" : "text-[#00D4B8]"}`}
            />
            <span>检查更新 (GitHub Releases)</span>
          </div>
          <p
            className={`mt-0.5 font-mono text-xs ${
              isLight ? "text-[#6B7280]" : "text-slate-400"
            }`}
          >
            当前版本：v{currentVersion}
          </p>
        </div>

        <button
          type="button"
          disabled={checking || downloading}
          onClick={() => void handleCheck()}
          className={
            isLight
              ? "inline-flex items-center gap-1.5 rounded-xl bg-[#2979FF] px-3.5 py-2 text-xs font-semibold text-white active:opacity-90 disabled:opacity-50 cursor-pointer"
              : "uu-btn-primary inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold disabled:opacity-50 cursor-pointer"
          }
        >
          {checking ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <RefreshCw className="h-3.5 w-3.5" />
          )}
          {checking ? "检查中..." : "检查更新"}
        </button>
      </div>

      {/* Optional Mirror Prefix Input */}
      <div className="mt-3">
        <label
          className={`mb-1 block text-[11px] font-medium ${
            isLight ? "text-[#4B5563]" : "text-slate-400"
          }`}
        >
          GitHub 加速镜像前缀（可选，国内网络可填 https://gh-proxy.com/）
        </label>
        <input
          value={mirrorUrl}
          onChange={(e) => handleMirrorChange(e.target.value)}
          placeholder="留空直连 GitHub，或填 https://gh-proxy.com/"
          className={
            isLight
              ? "w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3 py-2 font-mono text-xs text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF] focus:bg-white"
              : "w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2 font-mono text-xs text-white placeholder-slate-500 outline-none focus:border-[#00D4B8]"
          }
        />
      </div>

      {/* Error State */}
      {errorMsg && (
        <div
          className={`mt-3 flex items-start justify-between gap-2 rounded-xl px-3 py-2.5 text-xs ${
            isLight
              ? "border border-rose-200 bg-rose-50 text-rose-700"
              : "border border-rose-500/30 bg-rose-500/10 text-rose-300"
          }`}
        >
          <span className="flex items-start gap-1.5">
            <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
            <span>{errorMsg}</span>
          </span>
          <a
            href={GITHUB_RELEASES_PAGE}
            target="_blank"
            rel="noopener noreferrer"
            className="shrink-0 font-medium underline"
          >
            Releases
          </a>
        </div>
      )}

      {/* Result State */}
      {result && (
        <div
          className={`mt-3 rounded-xl p-3 text-xs ${
            isLight
              ? "border border-[#E5E7EB] bg-[#F8FAFC] text-[#1F2937]"
              : "border border-white/10 bg-[#0B0E14] text-slate-200"
          }`}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              {result.updateAvailable ? (
                <span
                  className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                    isLight
                      ? "bg-[#EFF6FF] text-[#2979FF]"
                      : "bg-[#00D4B8]/15 text-[#00D4B8]"
                  }`}
                >
                  发现新版本 {result.tagName}
                </span>
              ) : (
                <span
                  className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium ${
                    isLight
                      ? "bg-emerald-50 text-emerald-700"
                      : "bg-emerald-500/15 text-emerald-400"
                  }`}
                >
                  <CheckCircle2 className="h-3 w-3" />
                  已是最新版本 ({result.tagName})
                </span>
              )}
              {result.publishedAt && (
                <span className={isLight ? "text-[#6B7280]" : "text-slate-400"}>
                  {formatPublishedDate(result.publishedAt)}
                </span>
              )}
            </div>

            {result.asset && (
              <span
                className={`font-mono text-[11px] ${
                  isLight ? "text-[#6B7280]" : "text-slate-400"
                }`}
              >
                {result.asset.name}
                {result.asset.size > 0 ? ` (${formatBytesMb(result.asset.size)})` : ""}
              </span>
            )}
          </div>

          {result.changelog && (
            <pre
              className={`mt-2 max-h-36 overflow-y-auto whitespace-pre-wrap rounded-lg p-2.5 font-sans text-[11px] leading-relaxed ${
                isLight
                  ? "bg-white text-[#4B5563] ring-1 ring-[#E5E7EB]"
                  : "bg-white/5 text-slate-300"
              }`}
            >
              {result.changelog}
            </pre>
          )}

          {/* Live Android Download Progress */}
          {progress && progress.status !== "idle" && (
            <div className="mt-2.5 space-y-1.5">
              <div className="flex items-center justify-between text-[11px]">
                <span
                  className={
                    progress.status === "error"
                      ? isLight
                        ? "text-rose-600"
                        : "text-rose-400"
                      : isLight
                        ? "text-[#2979FF]"
                        : "text-[#00D4B8]"
                  }
                >
                  {progress.message || "正在处理更新..."}
                </span>
                <span className="font-mono tabular-nums">{progress.percent}%</span>
              </div>
              <div
                className={`h-1.5 w-full overflow-hidden rounded-full ${
                  isLight ? "bg-[#E5E7EB]" : "bg-white/10"
                }`}
              >
                <div
                  style={{ width: `${Math.min(100, Math.max(0, progress.percent))}%` }}
                  className={`h-full transition-all duration-150 ${
                    progress.status === "error"
                      ? "bg-rose-500"
                      : isLight
                        ? "bg-[#2979FF]"
                        : "bg-[#00D4B8]"
                  }`}
                />
              </div>
            </div>
          )}

          <div className="mt-3 flex flex-wrap items-center gap-2">
            {isAndroidNative && result.asset && (
              <button
                type="button"
                disabled={downloading}
                onClick={handleInstallAndroid}
                className="inline-flex items-center gap-1.5 rounded-xl bg-[#2979FF] px-3.5 py-2 text-xs font-semibold text-white active:opacity-90 disabled:opacity-50 cursor-pointer"
              >
                <Download className="h-3.5 w-3.5" />
                {downloading ? "正在下载 APK..." : "下载并安装 APK"}
              </button>
            )}

            <a
              href={result.downloadUrl || result.htmlUrl}
              target="_blank"
              rel="noopener noreferrer"
              className={
                isLight
                  ? "inline-flex items-center gap-1.5 rounded-xl border border-[#E5E7EB] bg-white px-3.5 py-2 text-xs font-medium text-[#374151] active:bg-[#F3F4F6]"
                  : "inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/5 px-3.5 py-2 text-xs font-medium text-slate-200 hover:bg-white/10"
              }
            >
              <ExternalLink className="h-3.5 w-3.5" />
              前往 Release 下载
            </a>
          </div>
        </div>
      )}
    </div>
  );
};
