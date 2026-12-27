import { Camera, type Frame as Preview, type PreviewStream } from "nsh-camera";
import { rustBackend } from "nsh-camera/rust";
import { QrError, qrError, type QrErrorCode } from "./errors";
import type { Frame, FrameSource } from "./frames";
import { registerFrameSource } from "./registry";

export function cameraFrames(preview: PreviewStream, release: () => void = () => {}): FrameSource {
  return {
    nextFrame: async () => {
      try {
        return lumaOf(await preview.nextFrame());
      } catch (error: unknown) {
        throw coded(error, "ERR_QR_FRAME_SOURCE_CLOSED");
      }
    },
    cancel: () => {
      preview.close().catch(() => {});
      release();
    },
  };
}

export function registerCamera(camera: Camera = new Camera({ backend: rustBackend() })): void {
  registerFrameSource(() => open(camera));
}

async function open(camera: Camera): Promise<FrameSource> {
  try {
    const found = await camera.devices();
    const wanted = found.find((info) => info.position === "back") ?? found[0];
    if (wanted === undefined) throw qrError("ERR_QR_UNSUPPORTED");
    const device = await camera.open(wanted.id);
    const release = () => {
      device.close().catch(() => {});
    };
    try {
      return cameraFrames(await device.startPreview(), release);
    } catch (error: unknown) {
      release();
      throw error;
    }
  } catch (error: unknown) {
    throw coded(error, "ERR_QR_UNSUPPORTED");
  }
}

function lumaOf(preview: Preview): Frame {
  const { width, height } = preview.resolution;
  const rgba = preview.data;
  if (rgba.length !== width * height * 4) throw qrError("ERR_QR_BACKEND");
  const luma = new Uint8Array(width * height);
  for (let at = 0; at < luma.length; at += 1) {
    const from = at * 4;
    luma[at] = (rgba[from] * 77 + rgba[from + 1] * 150 + rgba[from + 2] * 29) >> 8;
  }
  return { width, height, luma };
}

function coded(error: unknown, unavailable: QrErrorCode): QrError {
  if (error instanceof QrError) return error;
  switch ((error as { code?: unknown } | null)?.code) {
    case "ERR_CAMERA_PERMISSION_DENIED":
    case "ERR_CAMERA_PERMISSION_PERMANENTLY_DENIED":
    case "ERR_CAMERA_PERMISSION_RESTRICTED":
      return qrError("ERR_QR_PERMISSION_DENIED");
    case "ERR_CAMERA_NOT_AVAILABLE":
      return qrError(unavailable);
    case "ERR_CAMERA_ALREADY_RESOLVED":
    case "ERR_CAMERA_INTERRUPTED":
      return qrError("ERR_QR_FRAME_SOURCE_CLOSED");
    default:
      return qrError("ERR_QR_BACKEND");
  }
}
