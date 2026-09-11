import type { ReactNode } from "react";
import type { ActionId } from "../lib/types";

// One stroke, view box and optical size for all application-owned icons.
const paths = {
  search: (
    <>
      <circle cx="10.5" cy="10.5" r="6.5" />
      <path d="m16 16 4.5 4.5" />
    </>
  ),
  settings: (
    <>
      <path d="m9.5 3-.6 2.3-2 .9-2.2-.6-2 3.4 1.6 1.7v2.6l-1.6 1.7 2 3.4 2.2-.6 2 .9.6 2.3h4.9l.7-2.3 2-.9 2.2.6 2-3.4-1.6-1.7v-2.6L21.3 9l-2-3.4-2.2.6-2-.9-.7-2.3Z" />
      <circle cx="12" cy="12" r="3.2" />
    </>
  ),
  clipboard: (
    <>
      <path d="M9 4H6a1 1 0 0 0-1 1v15a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V5a1 1 0 0 0-1-1h-3" />
      <rect x="9" y="2" width="6" height="4" rx="1" />
      <path d="M9 11h6M9 15h6" />
    </>
  ),
  camera: (
    <>
      <path d="M8 5 6 8H4a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h16a1 1 0 0 0 1-1V9a1 1 0 0 0-1-1h-2l-2-3Z" />
      <circle cx="12" cy="13" r="3.5" />
    </>
  ),
  timer: (
    <>
      <circle cx="12" cy="13" r="8" />
      <path d="M10 2h4M12 2v3M18 6l1.5-1.5M12 9v4l2 1" />
    </>
  ),
  folder: (
    <path d="M3 8V5a1 1 0 0 1 1-1h5l2 3h9a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8h18" />
  ),
  globe: (
    <>
      <circle cx="12" cy="12" r="9" />
      <ellipse cx="12" cy="12" rx="4" ry="9" />
      <path d="M3 12h18M5 6.5h14M5 17.5h14" />
    </>
  ),
  notebook: (
    <>
      <rect x="5" y="3" width="15" height="18" rx="2" />
      <path d="M5 7H3M5 12H3M5 17H3M9 7h7M9 11h7" />
    </>
  ),
  file: (
    <>
      <path d="M14 3H6a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V8l-5-5Z" />
      <path d="M14 3v5h5M9 13h6M9 17h4" />
    </>
  ),
  chart: (
    <>
      <path d="M3 21h18" />
      <rect x="5" y="13" width="3" height="8" rx=".5" />
      <rect x="10.5" y="8" width="3" height="13" rx=".5" />
      <rect x="16" y="3" width="3" height="18" rx=".5" />
    </>
  ),
  sliders: (
    <>
      <path d="M3 6h8m4 0h6M3 12h3m4 0h11M3 18h11m4 0h3" />
      <circle cx="13" cy="6" r="2" />
      <circle cx="8" cy="12" r="2" />
      <circle cx="16" cy="18" r="2" />
    </>
  ),
  trash: (
    <>
      <path d="M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7" />
    </>
  ),
  apps: (
    <>
      <rect x="3" y="3" width="7" height="7" rx="1.5" />
      <rect x="14" y="3" width="7" height="7" rx="1.5" />
      <rect x="3" y="14" width="7" height="7" rx="1.5" />
      <rect x="14" y="14" width="7" height="7" rx="1.5" />
    </>
  ),
  wifi: (
    <>
      <path d="M2 8a15 15 0 0 1 20 0M5 11.5a10.5 10.5 0 0 1 14 0M8.5 15a5 5 0 0 1 7 0" />
      <circle cx="12" cy="19" r=".8" fill="currentColor" />
    </>
  ),
  ethernet: (
    <>
      <rect x="6" y="3" width="12" height="9" rx="1" />
      <path d="M9 3v4M12 3v4M15 3v4M12 12v5M4 17h16M4 17v4M12 17v4M20 17v4" />
    </>
  ),
  calculator: (
    <>
      <rect x="5" y="2" width="14" height="20" rx="2" />
      <path d="M8 6h8v4H8ZM8 14h1m6 0h1m-8 4h1m6 0h1" />
    </>
  ),
  bluetooth: <path d="m7 7 10 10-5 4V3l5 4L7 17" />,
  volume: (
    <>
      <path d="M4 9h4l5-4v14l-5-4H4ZM17 8a6 6 0 0 1 0 8M20 5a10 10 0 0 1 0 14" />
    </>
  ),
  monitor: (
    <>
      <rect x="3" y="3" width="18" height="13" rx="2" />
      <path d="M12 16v5M8 21h8" />
    </>
  ),
  info: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v6M12 7h.01" />
    </>
  ),
  download: (
    <>
      <path d="M12 3v12m-4-4 4 4 4-4M4 16v5h16v-5" />
    </>
  ),
  battery: (
    <>
      <rect x="2" y="6" width="17" height="12" rx="2" />
      <path d="M22 10v4M5 9h6v6H5Z" />
    </>
  ),
  palette: (
    <>
      <path d="M21 11a9 9 0 1 0-9 10h1a2 2 0 0 0 1.5-3.3 1.5 1.5 0 0 1 1-2.7H18a3 3 0 0 0 3-4Z" />
      <path d="M7 10h.01M10 6h.01M15 7h.01M6 15h.01" />
    </>
  ),
  lock: (
    <>
      <rect x="5" y="10" width="14" height="11" rx="2" />
      <path d="M8 10V7a4 4 0 0 1 8 0v3M12 14v3" />
    </>
  ),
  clock: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 6v6l4 2" />
    </>
  ),
  drive: (
    <>
      <path d="m3 14 3-9h12l3 9" />
      <rect x="3" y="14" width="18" height="6" rx="2" />
      <path d="M16 17h2M6 17h.01" />
    </>
  ),
  pencil: (
    <>
      <path d="m4 16 12-12a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4ZM14 6l3 3" />
    </>
  ),
  star: (
    <path d="m12 3 2.8 5.8 6.4.9-4.6 4.5 1.1 6.3-5.7-3-5.7 3 1.1-6.3-4.6-4.5 6.4-.9Z" />
  ),
  close: <path d="m6 6 12 12M6 18 18 6" />,
  minus: <path d="M5 12h14" />,
  plus: <path d="M12 5v14M5 12h14" />,
  image: (
    <>
      <rect x="3" y="3" width="18" height="18" rx="2" />
      <circle cx="8" cy="8" r="1.5" />
      <path d="m3 17 5-5 4 4 4-6 5 7" />
    </>
  ),
  text: (
    <>
      <path d="m3 18 5-12 5 12M5 14h6M20 18v-6a3 3 0 1 0 0 3" />
    </>
  ),
  keyboard: (
    <>
      <rect x="2" y="5" width="20" height="14" rx="2" />
      <path d="M6 9h.01M10 9h.01M14 9h.01M18 9h.01M6 12h.01M10 12h.01M14 12h.01M18 12h.01M7 16h10" />
    </>
  ),
  appearance: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 3v18" />
    </>
  ),
  window: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="M3 9h18" />
    </>
  ),
  check: <path d="m5 12 4 4L19 6" />,
  copy: (
    <>
      <rect x="8" y="8" width="13" height="13" rx="2" />
      <path d="M16 8V3H3v13h5" />
    </>
  ),
} satisfies Record<string, ReactNode>;

export type IconName = keyof typeof paths;

export function UiIcon({
  name,
  size = 20,
  filled = false,
}: {
  name: IconName;
  size?: number;
  filled?: boolean;
}) {
  return (
    <svg
      className="ui-icon"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill={filled ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {paths[name]}
    </svg>
  );
}

const actionIcons: Record<ActionId, IconName> = {
  clipboard: "clipboard",
  screenshot: "camera",
  screenshot_delay: "timer",
  draft: "notebook",
  settings_home: "settings",
  settings_network: "globe",
  settings_wifi: "wifi",
  settings_ethernet: "ethernet",
  settings_bluetooth: "bluetooth",
  settings_display: "monitor",
  settings_sound: "volume",
  settings_apps: "apps",
  settings_about: "info",
  settings_update: "download",
  settings_power: "battery",
  settings_personalization: "palette",
  settings_privacy: "lock",
  settings_time: "clock",
  settings_storage: "drive",
  task_manager: "chart",
  recycle_bin: "trash",
  calculator: "calculator",
  notepad: "pencil",
  control_panel: "sliders",
  explorer: "folder",
};

export function ActionIcon({
  action,
  size = 24,
}: {
  action?: ActionId | null;
  size?: number;
}) {
  return (
    <UiIcon
      name={action ? (actionIcons[action] ?? "apps") : "apps"}
      size={size}
    />
  );
}
