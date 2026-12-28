#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
target=$1
work=$(mktemp -d)
failed=0

package() {
  local app="$work/$1" dependency="$2"
  mkdir -p "$app"
  cd "$app"
  echo "{ \"name\": \"QR $1\", \"id\": \"dev.supernsh.qrcode.$1\", \"entry\": \"App.tsx\", \"dependencies\": { \"nsh-qr-code\": $dependency } }" > nsh.json
  cat > App.tsx <<'TSX'
import { mount, Text } from "nsh";
import { generate } from "nsh-qr-code";

mount(() => <Text>{typeof generate}</Text>);
TSX
  local extra=(--sign -)
  if [ "$target" = android ]; then extra=(--abi x86_64); fi
  nsh package App.tsx --target "$target" "${extra[@]}" --app-version 0.1.0 --build 1 --out "$app/out"
  cd "$root"
}

declares_camera() {
  local out="$work/$1/out"
  if [ "$target" = android ]; then
    local tools
    tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
    "$tools/aapt2" dump permissions "$out"/*.apk | grep -q 'android.permission.CAMERA'
  else
    local bundle
    bundle=$(ls -d "$out"/*.app)
    local usage=0 entitled=0
    grep -q NSCameraUsageDescription <(plutil -p "$bundle/Contents/Info.plist") && usage=1
    grep -q com.apple.security.device.camera <(codesign -d --entitlements - --xml "$bundle" 2>/dev/null) && entitled=1
    echo "$1: usage description $usage, camera entitlement $entitled"
    [ "$usage" = "$entitled" ] || { echo "$1 declares only half of the camera access" >&2; failed=1; }
    [ "$usage" = 1 ]
  fi
}

declares_microphone() {
  local out="$work/$1/out"
  if [ "$target" = android ]; then
    local tools
    tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
    "$tools/aapt2" dump permissions "$out"/*.apk | grep -q 'android.permission.RECORD_AUDIO'
  else
    local bundle
    bundle=$(ls -d "$out"/*.app)
    grep -q NSMicrophoneUsageDescription <(plutil -p "$bundle/Contents/Info.plist") ||
      grep -q com.apple.security.device.audio-input <(codesign -d --entitlements - --xml "$bundle" 2>/dev/null)
  fi
}

package without "{ \"path\": \"$root\" }"
if declares_camera without; then
  echo "an app that only generates codes declares the camera" >&2
  failed=1
fi
package with "{ \"path\": \"$root\", \"features\": [\"camera\"] }"
if ! declares_camera with; then
  echo "an app with the camera feature does not declare the camera" >&2
  failed=1
fi
if declares_microphone with; then
  echo "an app that scans declares the microphone" >&2
  failed=1
fi
exit "$failed"
