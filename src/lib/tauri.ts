import { invoke } from "@tauri-apps/api/core";

/**
 * Thin wrapper over Tauri IPC.
 *
 * Domain commands (classes, attendance sessions, verification) are not yet
 * implemented. Add typed command helpers here as the Rust command surface grows.
 */
export async function command<T = unknown>(
  name: string,
  args?: Record<string, unknown>,
): Promise<T> {
  return invoke(name, args);
}

export { invoke };
