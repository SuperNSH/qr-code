import { mount, signal, Text, View } from "nsh";
import { asQrError, QrScanner } from "nsh-qr-code";

const answers = signal<string[]>([]);
const finished = signal(false);
const scanner = new QrScanner();

async function step(name: string, body: () => Promise<string>) {
  let answer: string;
  try {
    answer = await body();
  } catch (error) {
    answer = asQrError(error).code;
  }
  console.log(`${name} ${answer}`);
  answers.set([...answers(), `${name} ${answer}`]);
}

async function run() {
  await step("check", () => scanner.cameraPermission());
  await step("first", () => scanner.requestCameraPermission());
  await step("after", () => scanner.cameraPermission());
  await new Promise<void>((resolve) => setTimeout(resolve, 3000));
  await step("second", () => scanner.requestCameraPermission());
  await step("then", () => scanner.cameraPermission());
  finished.set(true);
}

function App() {
  run();
  return (
    <View class="flex-1 gap-1 p-4">
      {answers().map((line) => (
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
