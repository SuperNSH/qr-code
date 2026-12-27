import { expect, open, test } from "nsh/test";

test(
  "a camera the user allowed reads as granted",
  async () => {
    const app = await open("../fixtures/permission.tsx");
    await app.waitFor("id:finished", { timeout: 80000 });
    expect(app.texts().filter((line) => line !== "finished")).toEqual([
      "check granted",
      "first granted",
      "after granted",
      "second granted",
      "then granted",
    ]);
  },
  120000,
);
