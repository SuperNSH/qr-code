import { generate } from "nsh-qr-code";

export async function qrSvg(payload: string): Promise<string> {
  const matrix = await generate(payload);
  return matrix.toSvg();
}
