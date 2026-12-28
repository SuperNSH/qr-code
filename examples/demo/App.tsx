import { effect, mount, signal, Text, View } from "nsh";
import { asQrError, generate, type Frame, type QrMatrix, QrScanner } from "nsh-qr-code";
import { fakeFrameSource, memoryBackend } from "nsh-qr-code/memory";

const PAYLOADS = [
  "https://nsh.dev",
  "Hello from nsh-qr-code",
  "WIFI:T:WPA;S:nsh;P:correct horse battery staple;;",
];

const backend = memoryBackend();
const scanner = new QrScanner({ backend });
const camera = new QrScanner();
const access = signal("Camera access: not asked");
const selected = signal(0);
const attempt = signal(0);
const preview = signal<string[]>([]);
const status = signal("Ready");
const details = signal("Press a payload to draw a code and read it back");

function frameOf(matrix: QrMatrix): Frame {
  const quiet = 4;
  const scale = 4;
  const side = (matrix.size + quiet * 2) * scale;
  const luma = new Uint8Array(side * side).fill(255);
  for (let y = 0; y < matrix.size; y += 1) {
    for (let x = 0; x < matrix.size; x += 1) {
      if (!matrix.modules[y * matrix.size + x]) continue;
      for (let dy = 0; dy < scale; dy += 1) {
        for (let dx = 0; dx < scale; dx += 1) {
          luma[((quiet + y) * scale + dy) * side + (quiet + x) * scale + dx] = 0;
        }
      }
    }
  }
  return { width: side, height: side, luma };
}

function draw(matrix: QrMatrix): string[] {
  const quiet = 4;
  const rows: string[] = [];
  for (let y = -quiet; y < matrix.size + quiet; y += 1) {
    let row = "";
    for (let x = -quiet; x < matrix.size + quiet; x += 1) {
      const inside = x >= 0 && y >= 0 && x < matrix.size && y < matrix.size;
      row += inside && matrix.modules[y * matrix.size + x] ? "██" : "  ";
    }
    rows.push(row);
  }
  return rows;
}

async function run() {
  const payload = PAYLOADS[selected()];
  status.set("Drawing the code");
  preview.set([]);
  details.set(`${payload.length} bytes`);
  try {
    const matrix = await generate(payload);
    preview.set(draw(matrix));
    details.set(`Version ${matrix.version} · ${matrix.ecLevel} correction · ${matrix.size} × ${matrix.size} modules`);
    backend.setFrameSource(fakeFrameSource([frameOf(matrix)]));
    status.set("Reading it back from a frame");
    const code = await scanner.scan({ timeoutMs: 2000 });
    status.set(code.text === payload ? "Decoded the code it just drew" : `Decoded: ${code.text}`);
    details.set(`${code.text} · ${code.ecLevel} correction · version ${code.version}`);
  } catch (error) {
    status.set(asQrError(error).code);
  }
}

async function askForCamera() {
  try {
    access.set(`Camera access: ${await camera.requestCameraPermission()}`);
  } catch (error) {
    access.set(`Camera access: ${asQrError(error).code}`);
  }
}

function App() {
  effect(() => {
    selected();
    attempt();
    void run();
  });
  return (
    <View class="flex-1 gap-4 bg-background p-6 text-foreground">
      <View class="gap-1">
        <Text class="text-2xl">nsh-qr-code</Text>
        <Text class="text-sm opacity-70">
          Generate a QR code, render it to a grayscale frame, and decode it with the memory backend.
        </Text>
      </View>
      <View class="flex-row flex-wrap gap-2">
        <Each of={PAYLOADS} key="index">
          {(payload, index) => (
            <Text
              role="button"
              testID={`payload-${index()}`}
              onPress={() => selected.set(index())}
              class={selected() === index()
                ? "rounded-(--radius) bg-primary px-3 py-2 text-primary-foreground text-sm"
                : "rounded-(--radius) bg-muted px-3 py-2 text-sm"}
            >
              {payload()}
            </Text>
          )}
        </Each>
      </View>
      <View class="rounded-(--radius) border border-border bg-white p-4">
        {preview().length === 0 ? (
          <Text class="text-black">Drawing…</Text>
        ) : (
          <Text testID="preview" class="whitespace-pre font-mono text-xs leading-none text-black">
            {preview().join("\n")}
          </Text>
        )}
      </View>
      <View class="gap-1">
        <Text testID="status" class="text-base">{status()}</Text>
        <Text testID="details" class="text-sm opacity-70">{details()}</Text>
      </View>
      <Text
        testID="again"
        role="button"
        onPress={() => attempt.set(attempt() + 1)}
        class="self-start rounded-(--radius) bg-muted px-3 py-2"
      >
        Draw and decode again
      </Text>
      <Text
        testID="camera"
        role="button"
        onPress={() => void askForCamera()}
        class="self-start rounded-(--radius) bg-muted px-3 py-2"
      >
        Ask for camera access
      </Text>
      <Text testID="access" class="text-sm opacity-70">{access()}</Text>
    </View>
  );
}

mount(App);
