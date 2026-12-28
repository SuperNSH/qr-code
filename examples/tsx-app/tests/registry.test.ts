import { expect, test } from "nsh/test";
import { fakeFrameSource, QrScanner, registerFrameSource, unregisterFrameSource } from "nsh-qr-code";
import { codeFrame } from "./helpers";

const scan = () => new QrScanner().scan({ timeoutMs: 20000 });

test("a_registered_source_feeds_the_platform_scanner", async () => {
  await expect(scan()).rejects.toMatchObject({ code: "ERR_QR_UNSUPPORTED" });
  const frame = await codeFrame("registered");
  registerFrameSource(async () => fakeFrameSource([frame]));
  expect((await scan()).text).toBe("registered");
  unregisterFrameSource();
  await expect(scan()).rejects.toMatchObject({ code: "ERR_QR_UNSUPPORTED" });
});
