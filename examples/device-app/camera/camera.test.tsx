import { expect, open, test } from "nsh/test";

test(
  "the camera feeds a scan until its time limit and is released",
  async () => {
    const app = await open("../fixtures/camera.tsx");
    await app.waitFor("id:finished", { timeout: 120000 });
    const lines = app.texts().filter((line) => line !== "finished");
    console.log(lines.join("\n"));
    const round = ["scan ERR_QR_TIMEOUT", "frames yes", "in time yes", "released yes"];
    expect(lines.filter((line) => !line.startsWith("seen "))).toEqual(["permission granted", ...round, ...round]);
  },
  180000,
);
