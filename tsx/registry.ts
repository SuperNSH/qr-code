import type { FrameSource } from "./frames";

type Open = () => Promise<FrameSource>;

let registered: Open | null = null;

export function registerFrameSource(open: Open): void {
  registered = open;
}

export function unregisterFrameSource(): void {
  registered = null;
}

export async function openRegistered(): Promise<FrameSource | null> {
  return registered === null ? null : await registered();
}
