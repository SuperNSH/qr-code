import { expect, test } from "nsh/test";
import { decodeFrame, generate, type Frame } from "nsh-qr-code";
import * as codes from "./codes";
import { frameOf } from "./helpers";

function drawn(rows: string[]): Frame {
  const modules = rows.flatMap((row) => [...row].map((cell) => cell === "#"));
  return frameOf({ size: rows.length, modules, ecLevel: "medium", version: 2, toSvg: () => "" }, 4);
}

async function only(frame: Frame) {
  const found = await decodeFrame(frame);
  expect(found.length).toBe(1);
  return found[0];
}

test("a_gs1_code_keeps_its_group_separator", async () => {
  const code = await only(drawn(codes.gs1));
  expect(code.text).toBe("010491234512345910ABC\u001d2199%");
  expect(code.gs1).toBe(true);
  expect(code.eci).toBe(null);
});

test("an_application_indicator_comes_before_the_data", async () => {
  const code = await only(drawn(codes.fnc1Second));
  expect(code.text).toBe("aAB-12");
  expect(code.applicationIndicator).toBe("a");
  expect(code.gs1).toBe(false);
});

test("an_eci_names_the_charset_of_the_text", async () => {
  const utf8 = await only(drawn(codes.eciUtf8));
  expect(utf8.text).toBe("héllo ✓");
  expect(utf8.eci).toBe(26);
  const japanese = await only(drawn(codes.eciShiftJis));
  expect(japanese.text).toBe("日本");
  expect([...japanese.bytes]).toEqual([0x93, 0xfa, 0x96, 0x7b]);
  expect((await only(drawn(codes.eciGreek))).text).toBe("αβγ");
});

test("kanji_mode_reads_as_japanese_text", async () => {
  expect((await only(drawn(codes.kanji))).text).toBe("点茗");
});

test("bytes_that_are_not_utf8_read_as_latin1", async () => {
  expect((await only(drawn(codes.latin1))).text).toBe("café");
});

test("one_part_of_a_structured_append_reads", async () => {
  const code = await only(drawn(codes.structuredAppend));
  expect(code.text).toBe("part one");
  expect(code.structuredAppend).toEqual({ index: 0, total: 2, parity: 0x5a });
});

test("a_white_on_black_code_reads", async () => {
  const frame = drawn(codes.latin1);
  const luma = frame.luma.map((shade) => 255 - shade);
  expect((await only({ ...frame, luma })).text).toBe("café");
});

test("japanese_text_is_stored_as_its_utf8_bytes", async () => {
  const text = "こんにちは世界";
  const code = await only(frameOf(await generate(text), 4));
  expect([...code.bytes]).toEqual([...new TextEncoder().encode(text)]);
  expect(code.text).toBe(text);
});
