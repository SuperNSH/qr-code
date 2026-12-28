#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/.."
python3 -u scripts/android-permission-taps.py &
taps=$!
status=0
cd examples/device-app
nsh test --target android permission/permission.test.tsx || status=1
kill "$taps" 2>/dev/null
adb shell pm grant com.longbridge.nsh.host android.permission.CAMERA || true
nsh test --target android tests/device.test.tsx || status=1
nsh test --target android camera/camera.test.tsx || status=1
if [ "$status" != 0 ]; then
  adb logcat -d -t 3000 | grep -iE "qr|AndroidRuntime|DEBUG|FATAL|nsh" | tail -200
fi
exit "$status"
