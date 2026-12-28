import { expect, open, test } from "nsh/test";

test(
  "the real backend answers on this system",
  async () => {
    const app = await open("../App.tsx");
    await app.waitFor("id:finished", { timeout: 120000 });
    const lines = app.texts().filter((line) => line.startsWith("ok ") || line.startsWith("FAIL "));
    console.log(lines.join("\n"));
    expect(lines.filter((line) => line.startsWith("FAIL "))).toEqual([]);
    expect(lines.length).toBe(4);
  },
  180000,
);
