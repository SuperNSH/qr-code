import { mount, signal, Text, View } from "nsh";
import { asQrError, decodeFrame, type Frame, generate, type QrMatrix, QrScanner } from "nsh-qr-code";

const lines = signal<string[]>([]);
const finished = signal(false);
const scanner = new QrScanner();

function frameOf(matrix: QrMatrix): Frame {
  const scale = 4;
  const side = (matrix.size + 8) * scale;
  const luma = new Uint8Array(side * side).fill(255);
  for (let y = 0; y < matrix.size * scale; y += 1) {
    for (let x = 0; x < matrix.size * scale; x += 1) {
      if (matrix.modules[Math.floor(y / scale) * matrix.size + Math.floor(x / scale)]) {
        luma[(y + 4 * scale) * side + x + 4 * scale] = 0;
      }
    }
  }
  return { width: side, height: side, luma };
}

async function check(name: string, body: () => Promise<string>, wanted: string[]) {
  let answer: string;
  try {
    answer = await body();
  } catch (error) {
    answer = asQrError(error).code;
  }
  const line = `${wanted.includes(answer) ? "ok" : "FAIL"} ${name}: ${answer}`;
  console.log(line);
  lines.set([...lines(), line]);
}

async function run() {
  const text = "こんにちは https://nsh.dev";
  await check(
    "round trip",
    async () => (await decodeFrame(frameOf(await generate(text))))[0].text,
    [text],
  );
  await check("permission", () => scanner.cameraPermission(), ["undetermined", "granted", "denied"]);
  await check(
    "scan without a camera",
    async () => (await scanner.scan({ timeoutMs: 5000 })).text,
    ["ERR_QR_UNSUPPORTED"],
  );
  await check("stop", async () => String(await scanner.stop()), ["false"]);
  finished.set(true);
}

function App() {
  run();
  return (
    <View class="flex-1 gap-1 p-4">
      {lines().map((line) => (
        <Text class="text-foreground">{line}</Text>
      ))}
      {finished() ? (
        <Text testID="finished" class="text-foreground">
          finished
        </Text>
      ) : null}
    </View>
  );
}

mount(App);
