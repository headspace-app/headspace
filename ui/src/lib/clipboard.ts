// Copy text (the webview's clipboard; no plugin needed for writing plain text).
export function writeText(text: string): Promise<void> {
  return navigator.clipboard.writeText(text);
}
