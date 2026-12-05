#!/usr/bin/env bash
# One-shot morowGram build: native Rust core + Gradle APK.
#
# Usage: scripts/build_morowgram.sh [beta|release]
# Secrets are read from the environment (TELEGRAM_API_ID/HASH, KEYSTORE_*, KEY_*), matching CI.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VARIANT="${1:-beta}"
WORKERS="${MOROW_WORKERS:-2}"
JVM_ARGS="${MOROW_JVM_ARGS:--Xmx4g -XX:MaxMetaspaceSize=1g}"

echo "== morowGram build: $VARIANT, workers=$WORKERS =="

# 1. Native core.
bash scripts/build_rust_android.sh

# 2. App.
chmod +x gradlew
if [ "$VARIANT" = "release" ]; then
  TASK="assembleAfatStandalone"
  EXTRA=""
else
  TASK="assembleAfatBeta"
  EXTRA="-PmorowThinLto"
fi

./gradlew ":TMessagesProj_AppStandalone:${TASK}" \
  --no-daemon --stacktrace --console=plain --build-cache --max-workers="$WORKERS" \
  --init-script gradle/ci-ndk-pin.init.gradle \
  "-Dorg.gradle.jvmargs=$JVM_ARGS" \
  ${RELEASE_STORE_PASSWORD:+-PRELEASE_STORE_PASSWORD="$RELEASE_STORE_PASSWORD"} \
  ${RELEASE_KEY_ALIAS:+-PRELEASE_KEY_ALIAS="$RELEASE_KEY_ALIAS"} \
  ${RELEASE_KEY_PASSWORD:+-PRELEASE_KEY_PASSWORD="$RELEASE_KEY_PASSWORD"} \
  ${EXTRA}

echo "== done: $(ls -1 TMessagesProj_AppStandalone/build/outputs/apk/**/*.apk 2>/dev/null | tr '\n' ' ') =="
