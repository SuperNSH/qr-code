import { qrError } from "./errors";
import type { EccLevel, GenerateOptions } from "./options";
import { rustGenerate } from "./rust";

export interface QrMatrix {
  size: number;
  modules: boolean[];
  ecLevel: EccLevel;
  version: number;
  toSvg(): string;
}

const CAPACITY: Record<EccLevel, number> = {
  low: 2953,
  medium: 2331,
  quartile: 1663,
  high: 1273,
};

function levelFor(byteLength: number): EccLevel {
  if (byteLength <= 255) return "high";
  if (byteLength <= 1071) return "medium";
  return "low";
}

export async function generate(data: Uint8Array | string, options: GenerateOptions = {}): Promise<QrMatrix> {
  const bytes = typeof data === "string" ? new TextEncoder().encode(data) : data;
  const quietZone = options.quietZone ?? 4;
  if (bytes.length === 0 || !Number.isSafeInteger(quietZone) || quietZone < 0 || quietZone > 4294967295) {
    throw qrError("ERR_QR_INVALID_ARGUMENT");
  }
  const ecLevel = options.ecLevel ?? levelFor(bytes.length);
  if (bytes.length > CAPACITY[ecLevel]) {
    throw qrError("ERR_QR_PAYLOAD_TOO_LARGE");
  }
  const matrix = await rustGenerate(bytes, { ecLevel, quietZone });
  return {
    size: matrix.size,
    modules: matrix.modules,
    ecLevel: matrix.ecLevel,
    version: matrix.version,
    toSvg: () => matrix.svg,
  };
}
