import { expect, open, test } from "nsh/test";

test(
  "a refused camera permission can be asked for again",
  async () => {
    const app = await open("../fixtures/permission.tsx");
    await app.waitFor("id:finished", { timeout: 200000 });
    expect(app.texts().filter((line) => line !== "finished")).toEqual([
      "check undetermined",
      "first denied",
      "after undetermined",
      "second granted",
      "then granted",
    ]);
  },
  240000,
);
