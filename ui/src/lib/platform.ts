// What platform the app runs on, and the names of things that differ between them. The
// webview's user agent says it: WebKit on macOS ("Macintosh"), WebView2 on Windows
// ("Windows NT"), WebKitGTK on Linux ("Linux").

const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;

export type Platform = 'mac' | 'windows' | 'linux';

export function detectPlatform(userAgent: string): Platform {
  if (/Macintosh|Mac OS X/.test(userAgent)) return 'mac';
  if (/Windows/.test(userAgent)) return 'windows';
  return 'linux';
}

export const platform = detectPlatform(ua);
export const isMac = platform === 'mac';
export const isWindows = platform === 'windows';
export const isLinux = platform === 'linux';

/** "Reveal in Finder" and the like. */
export const REVEAL_LABEL = isMac ? 'Reveal in Finder' : isWindows ? 'Show in File Explorer' : 'Show in File Manager';

/** Terminal apps suggested in Preferences (what `open -a`, Windows or $PATH knows them as). */
export const TERMINALS: Record<Platform, string[]> = {
  mac: ['Terminal', 'iTerm', 'Warp', 'Ghostty', 'kitty', 'WezTerm', 'Alacritty', 'Termex'],
  windows: ['Windows Terminal', 'PowerShell', 'pwsh', 'Command Prompt', 'Git Bash'],
  linux: ['gnome-terminal', 'kgx', 'konsole', 'xfce4-terminal', 'tilix', 'kitty', 'alacritty', 'wezterm', 'foot', 'xterm'],
};

/** What an empty terminal setting means. */
export const DEFAULT_TERMINAL: Record<Platform, string> = {
  mac: 'Terminal',
  windows: 'Windows Terminal',
  linux: 'Automatic',
};
