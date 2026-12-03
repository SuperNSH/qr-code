import type { FrameSource } from "./frames";
import type { PermissionState } from "./options";

export interface QrBackend {
  cameraPermission(): Promise<PermissionState>;
  requestCameraPermission(): Promise<PermissionState>;
  frameSource(): Promise<FrameSource | null>;
}
