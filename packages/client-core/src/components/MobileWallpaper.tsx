import React from "react";
import { Laptop, Terminal } from "lucide-react";

export interface MobileWallpaperProps {
  className?: string;
}

/**
 * Stylized blue abstract bloom desktop wallpaper inspired by UU Remote's device preview cards.
 * Pure SVG + CSS gradients — zero external assets, crisp at any DPR.
 */
export const MobileWallpaper: React.FC<MobileWallpaperProps> = ({ className = "" }) => {
  return (
    <div
      className={`relative overflow-hidden bg-gradient-to-br from-[#C8DBF0] via-[#A9C7E8] to-[#8FB7E4] ${className}`}
    >
      <svg
        viewBox="0 0 400 240"
        preserveAspectRatio="xMidYMid slice"
        className="h-full w-full"
        aria-hidden="true"
      >
        <defs>
          <radialGradient id="uu-bg-glow" cx="52%" cy="46%" r="65%">
            <stop offset="0%" stopColor="#E4F0FB" />
            <stop offset="55%" stopColor="#B8D4F0" />
            <stop offset="100%" stopColor="#89B2E0" />
          </radialGradient>
          <linearGradient id="uu-petal-back" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor="#3B9BFF" />
            <stop offset="55%" stopColor="#1B66F5" />
            <stop offset="100%" stopColor="#0D3499" />
          </linearGradient>
          <linearGradient id="uu-petal-mid" x1="10%" y1="0%" x2="90%" y2="100%">
            <stop offset="0%" stopColor="#63B8FF" />
            <stop offset="48%" stopColor="#267BFF" />
            <stop offset="100%" stopColor="#1044BD" />
          </linearGradient>
          <linearGradient id="uu-petal-front" x1="0%" y1="15%" x2="100%" y2="85%">
            <stop offset="0%" stopColor="#8ED0FF" />
            <stop offset="40%" stopColor="#2D86FF" />
            <stop offset="100%" stopColor="#0E38A6" />
          </linearGradient>
          <linearGradient id="uu-petal-deep" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor="#1E60E8" />
            <stop offset="100%" stopColor="#071E66" />
          </linearGradient>
        </defs>

        <rect width="400" height="240" fill="url(#uu-bg-glow)" />

        {/* Back upper petal */}
        <path
          d="M145,170 C105,118 130,36 226,24 C290,16 322,68 286,122 C258,164 196,192 145,170 Z"
          fill="url(#uu-petal-back)"
          opacity="0.92"
        />

        {/* Right deep fold */}
        <path
          d="M210,145 C255,95 335,105 344,158 C350,196 305,232 246,225 C195,220 180,180 210,145 Z"
          fill="url(#uu-petal-deep)"
          opacity="0.95"
        />

        {/* Mid flowing wave */}
        <path
          d="M84,158 C78,108 134,70 198,86 C252,100 282,66 266,34 C298,64 294,132 238,168 C184,202 90,202 84,158 Z"
          fill="url(#uu-petal-mid)"
        />

        {/* Front luminous ribbon */}
        <path
          d="M74,178 C95,126 168,118 214,152 C252,180 296,162 316,134 C312,188 256,226 184,220 C122,214 62,208 74,178 Z"
          fill="url(#uu-petal-front)"
          opacity="0.96"
        />

        {/* Crisp highlight ridge */}
        <path
          d="M118,142 C154,104 224,96 262,56"
          fill="none"
          stroke="#BFE4FF"
          strokeWidth="2.5"
          strokeLinecap="round"
          opacity="0.65"
        />
        <path
          d="M96,174 C142,138 205,145 256,178"
          fill="none"
          stroke="#9BD4FF"
          strokeWidth="2"
          strokeLinecap="round"
          opacity="0.55"
        />
      </svg>
    </div>
  );
};

export interface OsBadgeIconProps {
  os?: string;
  className?: string;
}

/**
 * Clean vector OS badge matching UU Remote's blue Windows 4-pane icon (or Linux/macOS vector).
 */
export const OsBadgeIcon: React.FC<OsBadgeIconProps> = ({ os = "windows", className = "h-4 w-4" }) => {
  const lower = os.toLowerCase();
  if (lower.includes("linux") || lower.includes("ubuntu")) {
    return (
      <span className="inline-flex h-5 w-5 items-center justify-center rounded-md bg-[#F97316] text-white">
        <Terminal className="h-3 w-3" />
      </span>
    );
  }
  if (lower.includes("mac") || lower.includes("darwin")) {
    return (
      <span className="inline-flex h-5 w-5 items-center justify-center rounded-md bg-[#1F2937] text-white">
        <Laptop className="h-3 w-3" />
      </span>
    );
  }
  return (
    <span className="inline-flex h-5 w-5 items-center justify-center rounded-md bg-[#2979FF] text-white">
      <svg viewBox="0 0 16 16" fill="currentColor" className={className} aria-hidden="true">
        <rect x="2" y="2" width="5.2" height="5.2" rx="0.8" />
        <rect x="8.8" y="2" width="5.2" height="5.2" rx="0.8" />
        <rect x="2" y="8.8" width="5.2" height="5.2" rx="0.8" />
        <rect x="8.8" y="8.8" width="5.2" height="5.2" rx="0.8" />
      </svg>
    </span>
  );
};
