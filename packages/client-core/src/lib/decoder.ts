import { VideoCodec } from "./types";

export interface DecodedFrameHeader {
  codec: VideoCodec;
  isKeyframe: boolean;
  isHdr: boolean;
  monitorId: number;
  width: number;
  height: number;
  timestampUs: number;
}

export interface ParsedBinaryFrame {
  header: DecodedFrameHeader;
  payload: Uint8Array;
}

export type DecoderEngineKind = "WebCodecs GPU" | "Canvas MJPEG";

export interface DecoderStats {
  decodeMs: number;
  decoderEngine: DecoderEngineKind;
  decodedFps: number;
}

export interface CanvasVideoDecoderCallbacks {
  onNeedKeyframe?: () => void;
  onFallbackToMjpeg?: (reason: string) => void;
  onFrameRendered?: (header: DecodedFrameHeader) => void;
}

/** High Profile Level 5.1 fallback (supports up to 4K / 2560x1600+). */
export const DEFAULT_H264_CODEC = "avc1.640033";

const MAX_KEYFRAME_RECOVERIES_BEFORE_FALLBACK = 2;
const MAX_DECODE_QUEUE_SIZE = 12;

const CODECS_BY_BYTE: Record<number, VideoCodec> = {
  0: "h264",
  1: "hevc",
  2: "hevc_hdr10",
  3: "mjpeg",
};

function toHexByte(value: number): string {
  return (value & 0xff).toString(16).toUpperCase().padStart(2, "0");
}

/**
 * Parses the H.264 Annex-B bitstream for an SPS NAL unit (nal_unit_type == 7,
 * e.g. 0x67 / 0x27 / 0x47) and builds the exact RFC 6381 `avc1.PPCCLL` codec
 * string from (profile_idc, constraint_set_flags, level_idc).
 */
export function extractH264CodecString(payload: Uint8Array): string | null {
  const len = payload.length;
  for (let i = 0; i + 4 < len; i++) {
    if (payload[i] !== 0x00 || payload[i + 1] !== 0x00) {
      continue;
    }
    let nalStart = -1;
    if (payload[i + 2] === 0x01) {
      nalStart = i + 3;
    } else if (payload[i + 2] === 0x00 && payload[i + 3] === 0x01) {
      nalStart = i + 4;
    }
    if (nalStart === -1 || nalStart + 3 >= len) {
      continue;
    }
    const nalHeader = payload[nalStart];
    const nalType = nalHeader & 0x1f;
    if (nalType === 7) {
      const profileIdc = payload[nalStart + 1];
      const constraintFlags = payload[nalStart + 2];
      const levelIdc = payload[nalStart + 3];
      return `avc1.${toHexByte(profileIdc)}${toHexByte(constraintFlags)}${toHexByte(levelIdc)}`;
    }
    i = nalStart - 1;
  }
  return null;
}

export function parseBinaryFrame(buffer: ArrayBuffer): ParsedBinaryFrame | null {
  if (buffer.byteLength < 24) return null;
  const view = new DataView(buffer);
  // Check "VDFR"
  if (
    view.getUint8(0) !== 0x56 ||
    view.getUint8(1) !== 0x44 ||
    view.getUint8(2) !== 0x46 ||
    view.getUint8(3) !== 0x52
  ) {
    return null;
  }
  const codec = CODECS_BY_BYTE[view.getUint8(4)];
  if (!codec) return null;
  const flags = view.getUint8(5);
  const monitorId = view.getUint16(6, true);
  const width = view.getUint32(8, true);
  const height = view.getUint32(12, true);
  const lo = view.getUint32(16, true);
  const hi = view.getUint32(20, true);
  const timestampUs = hi * 4294967296 + lo;
  return {
    header: {
      codec,
      isKeyframe: (flags & 1) !== 0,
      isHdr: (flags & 2) !== 0,
      monitorId,
      width,
      height,
      timestampUs,
    },
    payload: new Uint8Array(buffer, 24),
  };
}

export async function detectWebCodecsSupport(): Promise<{
  h264: boolean;
  hevc: boolean;
}> {
  if (typeof VideoDecoder === "undefined") {
    return { h264: false, hevc: false };
  }
  let h264 = false;
  let hevc = false;
  for (const codec of [DEFAULT_H264_CODEC, "avc1.4D002A", "avc1.42E028"]) {
    try {
      const res = await VideoDecoder.isConfigSupported({ codec });
      if (res.supported) {
        h264 = true;
        break;
      }
    } catch {
      // try next profile
    }
  }
  for (const codec of ["hvc1.1.6.L120.90", "hev1.1.6.L120.90"]) {
    try {
      const res = await VideoDecoder.isConfigSupported({ codec });
      if (res.supported) {
        hevc = true;
        break;
      }
    } catch {
      // try next profile
    }
  }
  return { h264, hevc };
}

export class CanvasVideoDecoder {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D | null;
  private decoder: VideoDecoder | null = null;
  private activeCodec: VideoCodec | null = null;
  private activeCodecString: string | null = null;
  private activeWidth = 0;
  private activeHeight = 0;
  private awaitingKeyframe = true;
  private mjpegBusy = false;
  private generation = 0;
  private consecutiveErrors = 0;
  private fallbackTriggered = false;
  private lastDecodedHeader: DecodedFrameHeader | null = null;
  private decodeMs = 0;
  private decoderEngine: DecoderEngineKind =
    typeof VideoDecoder !== "undefined" ? "WebCodecs GPU" : "Canvas MJPEG";
  private pendingDecodeFrames = new Map<
    number,
    { startedAtMs: number; header: DecodedFrameHeader }
  >();
  private renderedTimestampsMs: number[] = [];
  private onNeedKeyframe?: () => void;
  private onFallbackToMjpeg?: (reason: string) => void;
  private onFrameRendered?: (header: DecodedFrameHeader) => void;

  constructor(
    canvas: HTMLCanvasElement,
    callbacks?: CanvasVideoDecoderCallbacks | (() => void),
  ) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d", { alpha: false });
    if (typeof callbacks === "function") {
      this.onNeedKeyframe = callbacks;
    } else if (callbacks) {
      this.onNeedKeyframe = callbacks.onNeedKeyframe;
      this.onFallbackToMjpeg = callbacks.onFallbackToMjpeg;
      this.onFrameRendered = callbacks.onFrameRendered;
    }
  }

  private closeDecoderOnly() {
    if (this.decoder) {
      const old = this.decoder;
      this.decoder = null;
      try {
        if (old.state !== "closed") {
          old.close();
        }
      } catch {
        // ignore close errors
      }
    }
    this.activeCodec = null;
    this.activeCodecString = null;
    this.activeWidth = 0;
    this.activeHeight = 0;
  }

  public reset(clearErrorState = true) {
    this.generation += 1;
    this.awaitingKeyframe = true;
    this.mjpegBusy = false;
    this.lastDecodedHeader = null;
    this.pendingDecodeFrames.clear();
    this.renderedTimestampsMs = [];
    this.decodeMs = 0;
    this.closeDecoderOnly();
    if (clearErrorState) {
      this.consecutiveErrors = 0;
      this.fallbackTriggered = false;
    }
  }

  public getStats(): DecoderStats {
    const now = performance.now();
    const cutoff = now - 1000;
    while (this.renderedTimestampsMs.length > 0 && this.renderedTimestampsMs[0] < cutoff) {
      this.renderedTimestampsMs.shift();
    }
    return {
      decodeMs: Number(this.decodeMs.toFixed(2)),
      decoderEngine: this.decoderEngine,
      decodedFps: this.renderedTimestampsMs.length,
    };
  }

  private recordDecodedFrameTiming(elapsedMs: number) {
    const clamped = Math.max(0, elapsedMs);
    this.decodeMs =
      this.decodeMs === 0 ? clamped : this.decodeMs * 0.8 + clamped * 0.2;
    const now = performance.now();
    this.renderedTimestampsMs.push(now);
    const cutoff = now - 1000;
    while (this.renderedTimestampsMs.length > 0 && this.renderedTimestampsMs[0] < cutoff) {
      this.renderedTimestampsMs.shift();
    }
  }

  private handleDecodeFailure(reason: string) {
    this.generation += 1;
    this.awaitingKeyframe = true;
    this.closeDecoderOnly();
    this.consecutiveErrors += 1;

    if (this.consecutiveErrors <= MAX_KEYFRAME_RECOVERIES_BEFORE_FALLBACK) {
      this.onNeedKeyframe?.();
    } else if (!this.fallbackTriggered) {
      this.fallbackTriggered = true;
      this.onFallbackToMjpeg?.(reason);
    }
  }

  public async renderFrame(frame: ParsedBinaryFrame) {
    const { header, payload } = frame;
    const gen = this.generation;

    if (
      header.width > 0 &&
      header.height > 0 &&
      (this.canvas.width !== header.width || this.canvas.height !== header.height)
    ) {
      this.canvas.width = header.width;
      this.canvas.height = header.height;
    }

    if (header.codec === "mjpeg") {
      if (this.decoder) {
        this.closeDecoderOnly();
        this.awaitingKeyframe = true;
      }
      this.decoderEngine = "Canvas MJPEG";
      if (this.mjpegBusy || !this.ctx) return;
      this.mjpegBusy = true;
      const startedAtMs = performance.now();
      try {
        const copy = new Uint8Array(payload.byteLength);
        copy.set(payload);
        const blob = new Blob([copy.buffer], { type: "image/jpeg" });
        const bitmap = await createImageBitmap(blob);
        try {
          if (gen !== this.generation) {
            return;
          }
          this.ctx.drawImage(bitmap, 0, 0, this.canvas.width, this.canvas.height);
          this.recordDecodedFrameTiming(performance.now() - startedAtMs);
          this.consecutiveErrors = 0;
          this.onFrameRendered?.(header);
        } finally {
          bitmap.close();
        }
      } catch {
        // ignore transient corrupt jpeg
      } finally {
        if (gen === this.generation) {
          this.mjpegBusy = false;
        }
      }
      return;
    }

    if (typeof VideoDecoder === "undefined") {
      if (!this.fallbackTriggered) {
        this.fallbackTriggered = true;
        this.onFallbackToMjpeg?.("VideoDecoder API unavailable");
      }
      return;
    }

    // Never configure or feed delta frames while waiting for a keyframe (SPS/PPS + IDR)
    if (this.awaitingKeyframe && !header.isKeyframe) {
      return;
    }

    let desiredCodecStr: string;
    if (header.codec === "h264") {
      const parsedSps = header.isKeyframe ? extractH264CodecString(payload) : null;
      desiredCodecStr = parsedSps ?? this.activeCodecString ?? DEFAULT_H264_CODEC;
    } else if (header.codec === "hevc_hdr10") {
      desiredCodecStr = "hev1.2.4.L120.90";
    } else {
      desiredCodecStr = "hvc1.1.6.L120.90";
    }

    const needsReconfigure =
      !this.decoder ||
      this.decoder.state === "closed" ||
      this.activeCodec !== header.codec ||
      this.activeWidth !== header.width ||
      this.activeHeight !== header.height ||
      (header.isKeyframe && desiredCodecStr !== this.activeCodecString);

    if (needsReconfigure) {
      if (!header.isKeyframe) {
        this.awaitingKeyframe = true;
        this.onNeedKeyframe?.();
        return;
      }
      const configured = this.configureWebCodecs(
        header.codec,
        desiredCodecStr,
        header.width,
        header.height,
      );
      if (!configured) {
        return;
      }
    }

    if (this.awaitingKeyframe) {
      if (!header.isKeyframe) {
        return;
      }
      this.awaitingKeyframe = false;
    }

    if (!this.decoder || this.decoder.state !== "configured") return;

    if (!header.isKeyframe && this.decoder.decodeQueueSize > MAX_DECODE_QUEUE_SIZE) {
      this.handleDecodeFailure("WebCodecs decode queue overflow");
      return;
    }

    this.lastDecodedHeader = header;
    this.decoderEngine = "WebCodecs GPU";
    if (this.pendingDecodeFrames.size >= 64) {
      const oldestKey = this.pendingDecodeFrames.keys().next().value;
      if (oldestKey !== undefined) {
        this.pendingDecodeFrames.delete(oldestKey);
      }
    }
    this.pendingDecodeFrames.set(header.timestampUs, {
      startedAtMs: performance.now(),
      header,
    });

    try {
      const chunk = new EncodedVideoChunk({
        type: header.isKeyframe ? "key" : "delta",
        timestamp: header.timestampUs,
        data: payload,
      });
      this.decoder.decode(chunk);
    } catch (err) {
      this.pendingDecodeFrames.delete(header.timestampUs);
      const msg = err instanceof Error ? err.message : String(err);
      this.handleDecodeFailure(`WebCodecs decode error: ${msg}`);
    }
  }

  private configureWebCodecs(
    codec: VideoCodec,
    codecStr: string,
    width: number,
    height: number,
  ): boolean {
    this.generation += 1;
    const decoderGen = this.generation;
    this.closeDecoderOnly();
    this.mjpegBusy = false;
    this.activeCodec = codec;
    this.activeCodecString = codecStr;
    this.activeWidth = width;
    this.activeHeight = height;
    this.awaitingKeyframe = true;

    const createAndConfigure = (targetCodecStr: string) => {
      const dec = new VideoDecoder({
        output: (videoFrame) => {
          try {
            const pending = this.pendingDecodeFrames.get(videoFrame.timestamp);
            if (pending) {
              this.pendingDecodeFrames.delete(videoFrame.timestamp);
            }
            if (decoderGen !== this.generation) {
              return;
            }
            if (this.ctx) {
              const targetW = this.canvas.width || videoFrame.displayWidth;
              const targetH = this.canvas.height || videoFrame.displayHeight;
              if (targetW > 0 && targetH > 0) {
                this.ctx.drawImage(videoFrame, 0, 0, targetW, targetH);
              }
            }
            if (pending) {
              this.recordDecodedFrameTiming(performance.now() - pending.startedAtMs);
            }
            this.consecutiveErrors = 0;
            this.fallbackTriggered = false;
            const renderedHeader = pending?.header ?? this.lastDecodedHeader;
            if (renderedHeader) {
              this.onFrameRendered?.(renderedHeader);
            }
          } finally {
            videoFrame.close();
          }
        },
        error: (err) => {
          if (decoderGen !== this.generation) {
            return;
          }
          const msg = err instanceof Error ? err.message : String(err);
          this.handleDecodeFailure(`VideoDecoder error (${targetCodecStr}): ${msg}`);
        },
      });

      const cfg: VideoDecoderConfig = {
        codec: targetCodecStr,
        optimizeForLatency: true,
      };
      if (width > 0 && height > 0) {
        cfg.codedWidth = width;
        cfg.codedHeight = height;
      }
      dec.configure(cfg);
      this.decoder = dec;
      this.activeCodecString = targetCodecStr;
    };

    try {
      createAndConfigure(codecStr);
      return true;
    } catch (firstErr) {
      if (codec === "h264" && codecStr !== DEFAULT_H264_CODEC) {
        try {
          this.closeDecoderOnly();
          this.activeCodec = codec;
          this.activeWidth = width;
          this.activeHeight = height;
          createAndConfigure(DEFAULT_H264_CODEC);
          return true;
        } catch (fallbackErr) {
          const msg = fallbackErr instanceof Error ? fallbackErr.message : String(fallbackErr);
          this.handleDecodeFailure(
            `VideoDecoder configure failed (${codecStr} / ${DEFAULT_H264_CODEC}): ${msg}`,
          );
          return false;
        }
      }
      const msg = firstErr instanceof Error ? firstErr.message : String(firstErr);
      this.handleDecodeFailure(`VideoDecoder configure failed (${codecStr}): ${msg}`);
      return false;
    }
  }
}
