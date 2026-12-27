import { expect, open, test } from "nsh/test";

test(
  "a camera the user refused reads as denied",
  async () => {
    const app = await open("../fixtures/permission.tsx");
    await app.waitFor("id:finished", { timeout: 80000 });
    expect(app.texts().filter((line) => line !== "finished")).toEqual([
      "check denied",
      "first denied",
      "after denied",
      "second denied",
      "then denied",
    ]);
  },
  120000,
);
