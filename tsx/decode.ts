import { asQrError, qrError } from "./errors";
import type { Frame } from "./frames";
import type { EccLevel } from "./options";
import { rustDecodeImage } from "./rust";

export interface QrPoint {
  x: number;
  y: number;
}

export interface DecodedQr {
  text: string;
  bytes: Uint8Array;
  ecLevel: EccLevel;
  version: number;
  corners: [QrPoint, QrPoint, QrPoint, QrPoint];
  eci: number | null;
  gs1: boolean;
  applicationIndicator: string | null;
  structuredAppend: StructuredAppend | null;
}

export interface StructuredAppend {
  index: number;
  total: number;
  parity: number;
}

export async function decodeFrame(frame: Frame): Promise<DecodedQr[]> {
  if (frame.width <= 0 || frame.height <= 0 || frame.luma.length !== frame.width * frame.height) {
    throw qrError("ERR_QR_INVALID_ARGUMENT");
  }
  try {
    return await rustDecodeImage(frame);
  } catch (error) {
    throw asQrError(error);
  }
}
