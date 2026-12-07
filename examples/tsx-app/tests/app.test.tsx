import { open, test } from "nsh/test";

test("the app generates and decodes a code on the memory backend", async () => {
  const app = await open("../App.tsx", { clock: {} });
  await app.waitFor("text:idle");
  await app.press("id:round-trip");
  await app.waitFor("text:decoded nsh-qr-code");
});
