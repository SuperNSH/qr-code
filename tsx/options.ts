export type PermissionState = "undetermined" | "granted" | "denied";

export type EccLevel = "low" | "medium" | "quartile" | "high";

export interface ScanOptions {
  timeoutMs?: number;
}

export interface GenerateOptions {
  ecLevel?: EccLevel;
  quietZone?: number;
}
