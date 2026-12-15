// Menu and shortcut commands (ids from src-tauri/src/menu.rs) → actions.

export type CommandHandlers = Record<string, () => void>;

/** Run the handler for `id`; returns false for ids that have no action yet. */
export function runCommand(handlers: CommandHandlers, id: string): boolean {
  const handler = handlers[id];
  if (!handler) {
    console.info(`command not available yet: ${id}`);
    return false;
  }
  handler();
  return true;
}
