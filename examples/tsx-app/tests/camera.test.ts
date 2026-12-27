import { expect, test } from "nsh/test";
import { Camera, memoryBackend } from "nsh-camera";
import { QrScanner, unregisterFrameSource } from "nsh-qr-code";
import { registerCamera } from "nsh-qr-code/camera";
import { codeFrame } from "./helpers";

const scan = () => new QrScanner().scan({ timeoutMs: 20000 });

async function previewOf(text: string) {
  const { width, height, luma } = await codeFrame(text);
  const data = new Uint8Array(width * height * 4).fill(255);
  luma.forEach((grey, at) => data.fill(grey, at * 4, at * 4 + 3));
  return { data, resolution: { width, height }, orientation: "portrait-up" as const };
}

test("the_platform_scanner_reads_a_code_the_camera_shows", async () => {
  const backend = memoryBackend();
  backend.withDevices([{ id: "back", name: "Back", position: "back" }]);
  backend.queueFrames([await previewOf("through the camera")]);
  registerCamera(new Camera({ backend }));
  expect((await scan()).text).toBe("through the camera");
  await expect(scan()).rejects.toMatchObject({ code: "ERR_QR_FRAME_SOURCE_CLOSED" });
  registerCamera(new Camera({ backend: memoryBackend() }));
  await expect(scan()).rejects.toMatchObject({ code: "ERR_QR_UNSUPPORTED" });
  unregisterFrameSource();
});
