import React, { useState } from "react";
import {
  Copy,
  RefreshCw,
  Shield,
  Lock,
  Unlock,
  EyeOff,
  Monitor,
  Cpu,
  KeyRound,
  Check,
  UserX,
  Radio,
} from "lucide-react";
import { HostStatusSnapshot, PrivacyConfig, formatDeviceId } from "../lib/types";
import {
  disconnectAllSessions,
  rotateTempCode,
  setPermanentPassword,
  setRelayUrl,
  setUnlockCredential,
  updateHostPrivacy,
  writeClipboardText,
} from "../lib/platformBridge";
import { UpdateCheckCard } from "./UpdateCheckCard";

export interface HostPanelProps {
  status: HostStatusSnapshot | null;
  onRefresh: () => void;
}

export const HostPanel: React.FC<HostPanelProps> = ({ status, onRefresh }) => {
  const [copiedField, setCopiedField] = useState<string | null>(null);
  const [permPwInput, setPermPwInput] = useState("");
  const [relayInput, setRelayInput] = useState(status?.relay_url || "");
  const [unlockPinInput, setUnlockPinInput] = useState("");
  const [savingMsg, setSavingMsg] = useState<string | null>(null);

  const copyText = (key: string, text: string) => {
    void writeClipboardText(text);
    setCopiedField(key);
    setTimeout(() => setCopiedField(null), 1500);
  };

  if (!status) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-slate-400">
        正在初始化本机被控服务端...
      </div>
    );
  }

  const togglePrivacy = async (key: keyof PrivacyConfig) => {
    const next: PrivacyConfig = {
      ...status.privacy,
      [key]: !status.privacy[key],
    };
    await updateHostPrivacy(next);
    onRefresh();
  };

  const handleRotateCode = async () => {
    await rotateTempCode();
    onRefresh();
  };

  const handleSavePermPw = async (e: React.FormEvent) => {
    e.preventDefault();
    await setPermanentPassword(permPwInput.trim() || null);
    setPermPwInput("");
    setSavingMsg("固定安全密码已更新");
    setTimeout(() => setSavingMsg(null), 2000);
    onRefresh();
  };

  const handleSaveRelay = async (e: React.FormEvent) => {
    e.preventDefault();
    await setRelayUrl(relayInput.trim() || null);
    setSavingMsg("中继配置已保存（重启应用生效）");
    setTimeout(() => setSavingMsg(null), 2500);
    onRefresh();
  };

  const handleSaveUnlockPin = async (e: React.FormEvent) => {
    e.preventDefault();
    await setUnlockCredential(unlockPinInput);
    setUnlockPinInput("");
    setSavingMsg("本机解锁凭据已通过系统安全存储更新");
    setTimeout(() => setSavingMsg(null), 2500);
    onRefresh();
  };

  const minX = Math.min(...status.monitors.map((m) => m.x), 0);
  const minY = Math.min(...status.monitors.map((m) => m.y), 0);
  const maxX = Math.max(...status.monitors.map((m) => m.x + m.width), 1920);
  const maxY = Math.max(...status.monitors.map((m) => m.y + m.height), 1080);
  const spanW = Math.max(1, maxX - minX);
  const spanH = Math.max(1, maxY - minY);

  return (
    <div className="flex h-full flex-col gap-5 overflow-y-auto p-6">
      {savingMsg && (
        <div className="rounded-xl border border-[#00D4B8]/40 bg-[#00D4B8]/12 px-4 py-2 text-xs text-[#00D4B8]">
          {savingMsg}
        </div>
      )}

      {/* Top Row: ID & Code + Monitors */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
        <div className="uu-card rounded-2xl p-5 lg:col-span-7">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <span className="inline-flex h-2.5 w-2.5 rounded-full bg-emerald-400 shadow-[0_0_8px_#34d399]" />
              <span className="text-sm font-semibold text-white">本机可被控制</span>
              <span className="rounded-md bg-white/5 px-2 py-0.5 font-mono text-[11px] text-slate-300">
                ws://&lt;本机IP&gt;:{status.listen_port}/ws
              </span>
            </div>
            <span className="text-xs text-slate-400">
              {status.host_name} ({status.os})
            </span>
          </div>

          <div className="mt-5 grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="rounded-xl border border-white/8 bg-[#0B0E14] p-4">
              <div className="flex items-center justify-between text-xs text-slate-400">
                <span>本机设备 ID</span>
                <button
                  type="button"
                  onClick={() => copyText("id", status.device_id)}
                  className="flex items-center gap-1 text-[#00D4B8] hover:underline cursor-pointer"
                >
                  {copiedField === "id" ? (
                    <Check className="h-3.5 w-3.5" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  {copiedField === "id" ? "已复制" : "复制"}
                </button>
              </div>
              <div className="mt-2 font-mono text-2xl font-bold tracking-wider text-white tabular-nums">
                {formatDeviceId(status.device_id)}
              </div>
            </div>

            <div className="rounded-xl border border-white/8 bg-[#0B0E14] p-4">
              <div className="flex items-center justify-between text-xs text-slate-400">
                <span>临时访问验证码</span>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={handleRotateCode}
                    className="flex items-center gap-1 text-slate-300 hover:text-[#00D4B8] cursor-pointer"
                  >
                    <RefreshCw className="h-3.5 w-3.5" />
                    刷新
                  </button>
                  <button
                    type="button"
                    onClick={() => copyText("code", status.temp_code)}
                    className="flex items-center gap-1 text-[#00D4B8] hover:underline cursor-pointer"
                  >
                    {copiedField === "code" ? (
                      <Check className="h-3.5 w-3.5" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                    {copiedField === "code" ? "已复制" : "复制"}
                  </button>
                </div>
              </div>
              <div className="mt-2 font-mono text-2xl font-bold tracking-[0.22em] text-[#00D4B8] tabular-nums">
                {status.temp_code}
              </div>
            </div>
          </div>

          <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
            <form onSubmit={handleSavePermPw} className="flex gap-2">
              <input
                type="password"
                value={permPwInput}
                onChange={(e) => setPermPwInput(e.target.value)}
                placeholder={
                  status.has_permanent_password
                    ? "已设置固定密码（留空保存可清除）"
                    : "设置长期固定访问密码"
                }
                className="flex-1 rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2 text-xs text-white placeholder-slate-500 outline-none focus:border-[#00D4B8]"
              />
              <button
                type="submit"
                className="rounded-xl border border-white/10 bg-white/5 px-3 py-2 text-xs text-slate-200 hover:border-[#00D4B8]/50 cursor-pointer"
              >
                保存
              </button>
            </form>

            <form onSubmit={handleSaveRelay} className="flex gap-2">
              <input
                value={relayInput}
                onChange={(e) => setRelayInput(e.target.value)}
                placeholder="Relay 地址，如 ws://1.2.3.4:19780"
                className="flex-1 rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2 text-xs text-white placeholder-slate-500 outline-none focus:border-[#00D4B8]"
              />
              <button
                type="submit"
                className="rounded-xl border border-white/10 bg-white/5 px-3 py-2 text-xs text-slate-200 hover:border-[#00D4B8]/50 cursor-pointer"
              >
                Relay
              </button>
            </form>
          </div>
        </div>

        {/* Detected Monitors & Encoders */}
        <div className="uu-card flex flex-col justify-between rounded-2xl p-5 lg:col-span-5">
          <div>
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-sm font-semibold text-white">
                <Monitor className="h-4 w-4 text-[#00D4B8]" />
                本机显示器布局 ({status.monitors.length} 屏)
              </div>
              <div className="flex items-center gap-1.5 text-[11px] text-slate-400">
                <Cpu className="h-3.5 w-3.5 text-[#00D4B8]" />
                {status.encoders[0] || "mjpeg-rust"}
              </div>
            </div>

            <div className="relative mt-3 h-32 w-full overflow-hidden rounded-xl border border-white/8 bg-[#0B0E14] p-3">
              <div className="relative h-full w-full">
                {status.monitors.map((m) => {
                  const left = ((m.x - minX) / spanW) * 100;
                  const top = ((m.y - minY) / spanH) * 100;
                  const width = (m.width / spanW) * 100;
                  const height = (m.height / spanH) * 100;
                  return (
                    <div
                      key={m.id}
                      style={{
                        left: `${left}%`,
                        top: `${top}%`,
                        width: `${width}%`,
                        height: `${height}%`,
                      }}
                      className="absolute p-0.5"
                    >
                      <div
                        className={`flex h-full w-full flex-col items-center justify-center rounded-md border text-[10px] ${
                          m.is_primary
                            ? "border-[#00D4B8]/70 bg-[#00D4B8]/15 text-[#00D4B8]"
                            : "border-white/20 bg-white/5 text-slate-300"
                        }`}
                      >
                        <span className="font-semibold">
                          #{m.id + 1} {m.is_primary ? "主" : ""}
                        </span>
                        <span className="text-[9px] opacity-80">
                          {m.width}x{m.height}@{m.refresh_hz}
                        </span>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>

          <div className="mt-3 flex flex-wrap gap-1.5">
            {status.encoders.map((enc) => (
              <span
                key={enc}
                className="rounded-md border border-white/10 bg-white/5 px-2 py-0.5 font-mono text-[10px] text-slate-300"
              >
                {enc}
              </span>
            ))}
          </div>
        </div>
      </div>

      {/* Privacy Guard Section */}
      <div className="uu-card rounded-2xl p-5">
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-[#00D4B8]/15 text-[#00D4B8]">
              <Shield className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-semibold text-white">隐私防护中心</h3>
              <p className="text-xs text-slate-400">
                在公共场所或寝室无人值守时保护本机屏幕与输入安全（支持远控端实时切换）
              </p>
            </div>
          </div>

          {status.active_sessions.length > 0 && (
            <button
              type="button"
              onClick={async () => {
                await disconnectAllSessions();
                onRefresh();
              }}
              className="flex items-center gap-1.5 rounded-xl border border-rose-500/40 bg-rose-500/15 px-3 py-1.5 text-xs font-medium text-rose-300 hover:bg-rose-500/25 cursor-pointer"
            >
              <UserX className="h-3.5 w-3.5" />
              断开所有远控 ({status.active_sessions.length})
            </button>
          )}
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
          <button
            type="button"
            onClick={() => togglePrivacy("black_screen_block_input")}
            className={`flex flex-col justify-between rounded-xl border p-4 text-left transition cursor-pointer ${
              status.privacy.black_screen_block_input
                ? "border-[#00D4B8]/60 bg-[#00D4B8]/10"
                : "border-white/8 bg-[#0B0E14] hover:border-white/20"
            }`}
          >
            <div className="flex w-full items-center justify-between">
              <div className="flex items-center gap-2 text-sm font-medium text-white">
                <EyeOff className="h-4 w-4 text-[#00D4B8]" />
                被控黑屏与禁键鼠
              </div>
              <span
                className={`h-5 w-9 rounded-full p-0.5 transition ${
                  status.privacy.black_screen_block_input ? "bg-[#00D4B8]" : "bg-slate-700"
                }`}
              >
                <span
                  className={`block h-4 w-4 rounded-full bg-white transition ${
                    status.privacy.black_screen_block_input ? "translate-x-4" : ""
                  }`}
                />
              </span>
            </div>
            <p className="mt-2 text-xs leading-relaxed text-slate-400">
              远控连入时在物理屏幕覆盖防窥黑幕（远程画面正常采集），并屏蔽本机物理键盘与鼠标操作。紧急恢复：Ctrl+Alt+Shift+Home。
            </p>
          </button>

          <button
            type="button"
            onClick={() => togglePrivacy("auto_lock_on_disconnect")}
            className={`flex flex-col justify-between rounded-xl border p-4 text-left transition cursor-pointer ${
              status.privacy.auto_lock_on_disconnect
                ? "border-[#00D4B8]/60 bg-[#00D4B8]/10"
                : "border-white/8 bg-[#0B0E14] hover:border-white/20"
            }`}
          >
            <div className="flex w-full items-center justify-between">
              <div className="flex items-center gap-2 text-sm font-medium text-white">
                <Lock className="h-4 w-4 text-[#00D4B8]" />
                被控结束自动锁屏
              </div>
              <span
                className={`h-5 w-9 rounded-full p-0.5 transition ${
                  status.privacy.auto_lock_on_disconnect ? "bg-[#00D4B8]" : "bg-slate-700"
                }`}
              >
                <span
                  className={`block h-4 w-4 rounded-full bg-white transition ${
                    status.privacy.auto_lock_on_disconnect ? "translate-x-4" : ""
                  }`}
                />
              </span>
            </div>
            <p className="mt-2 text-xs leading-relaxed text-slate-400">
              当所有远控端主动断开或异常掉线时，自动调用系统锁屏（Windows LockWorkStation / Ubuntu loginctl lock-session）。
            </p>
          </button>

          <div
            className={`flex flex-col justify-between rounded-xl border p-4 text-left transition ${
              status.privacy.auto_unlock_on_connect
                ? "border-[#00D4B8]/60 bg-[#00D4B8]/10"
                : "border-white/8 bg-[#0B0E14]"
            }`}
          >
            <button
              type="button"
              onClick={() => togglePrivacy("auto_unlock_on_connect")}
              className="flex w-full items-center justify-between cursor-pointer"
            >
              <div className="flex items-center gap-2 text-sm font-medium text-white">
                <Unlock className="h-4 w-4 text-[#00D4B8]" />
                被控连入自动唤醒/解锁
              </div>
              <span
                className={`h-5 w-9 rounded-full p-0.5 transition ${
                  status.privacy.auto_unlock_on_connect ? "bg-[#00D4B8]" : "bg-slate-700"
                }`}
              >
                <span
                  className={`block h-4 w-4 rounded-full bg-white transition ${
                    status.privacy.auto_unlock_on_connect ? "translate-x-4" : ""
                  }`}
                />
              </span>
            </button>
            <p className="mt-2 text-[11px] leading-relaxed text-slate-400">
              {status.unlock_status.detail}
            </p>
            <form onSubmit={handleSaveUnlockPin} className="mt-2.5 flex gap-1.5">
              <input
                type="password"
                value={unlockPinInput}
                onChange={(e) => setUnlockPinInput(e.target.value)}
                placeholder={
                  status.unlock_status.configured
                    ? "已加密保存凭据（重设或留空清除）"
                    : "本机锁屏密码/PIN（DPAPI 加密）"
                }
                className="flex-1 rounded-lg border border-white/10 bg-[#0B0E14]/90 px-2.5 py-1.5 text-[11px] text-white placeholder-slate-500 outline-none focus:border-[#00D4B8]"
              />
              <button
                type="submit"
                className="flex items-center gap-1 rounded-lg bg-white/10 px-2.5 py-1 text-[11px] text-slate-200 hover:bg-[#00D4B8]/20 cursor-pointer"
              >
                <KeyRound className="h-3 w-3" />
                存储
              </button>
            </form>
          </div>
        </div>
      </div>

      {/* Active Sessions */}
      {status.active_sessions.length > 0 && (
        <div className="uu-card rounded-2xl p-4">
          <div className="mb-2 flex items-center gap-2 text-xs font-semibold text-slate-200">
            <Radio className="h-3.5 w-3.5 text-emerald-400" />
            当前活跃控制会话
          </div>
          <div className="space-y-1.5">
            {status.active_sessions.map((s) => (
              <div
                key={s.session_id}
                className="flex items-center justify-between rounded-lg bg-[#0B0E14] px-3 py-2 text-xs"
              >
                <span className="text-slate-200">
                  #{s.session_id} · {s.client_name}
                </span>
                <span className="font-mono text-slate-400">
                  订阅显示器: {s.subscribed_monitors.map((m) => `#${m + 1}`).join(", ") || "待订阅"}
                </span>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Software Update Card */}
      <UpdateCheckCard variant="dark" />
    </div>
  );
};
