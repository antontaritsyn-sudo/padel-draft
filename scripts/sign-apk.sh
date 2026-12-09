#!/bin/bash
# Подписывает собранный APK ключом из ~/.android-signing (ключ и пароль в репозиторий не попадают).
# Использование: scripts/sign-apk.sh [путь к unsigned.apk] [путь для результата]
set -euo pipefail
export JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home}"
SDK="${ANDROID_HOME:-/opt/homebrew/share/android-commandlinetools}"
BT="$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IN="${1:-$ROOT/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk}"
OUT="${2:-$ROOT/dist/sunday-padel.apk}"
PROPS="$HOME/.android-signing/sunday-padel.properties"
get() { grep "^$1=" "$PROPS" | cut -d= -f2-; }
mkdir -p "$(dirname "$OUT")"
ALIGNED="$(mktemp -t aligned).apk"
"$BT/zipalign" -f -p 4 "$IN" "$ALIGNED"
"$BT/apksigner" sign --ks "$(get storeFile)" --ks-key-alias "$(get alias)" \
  --ks-pass "pass:$(get storePassword)" --key-pass "pass:$(get keyPassword)" --out "$OUT" "$ALIGNED"
rm -f "$ALIGNED"
"$BT/apksigner" verify --verbose "$OUT" | head -4
ls -lh "$OUT"
