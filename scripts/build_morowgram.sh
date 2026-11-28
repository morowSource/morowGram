#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

TASK="${1:-assembleFullRelease}"
LOW_RAM="${MOROW_LOW_RAM:-auto}"

# Detect RAM (Linux / Termux)
TOTAL_MB=8192
if [ -r /proc/meminfo ]; then
    TOTAL_KB=$(awk '/MemTotal:/ {print $2}' /proc/meminfo)
    TOTAL_MB=$((TOTAL_KB / 1024))
fi

GRADLE_ARGS=("--no-daemon")
if [ "$LOW_RAM" = "1" ] || { [ "$LOW_RAM" = "auto" ] && [ "$TOTAL_MB" -le 16384 ]; }; then
    export GRADLE_OPTS="${GRADLE_OPTS:-} -Xmx4g -XX:MaxMetaspaceSize=1g"
    GRADLE_ARGS+=("--max-workers=2" "-Dorg.gradle.jvmargs=-Xmx4g -XX:MaxMetaspaceSize=1g")
    echo "[morowGram] Low-RAM profile enabled (${TOTAL_MB} MB RAM): -Xmx4g --max-workers=2"
fi

# Termux detection
if [ -n "${TERMUX_VERSION:-}" ] || [[ "${PREFIX:-}" == *"com.termux"* ]]; then
    echo "[morowGram] Termux environment detected"
    export AAPT2_OVERRIDE="${AAPT2_OVERRIDE:-$(command -v aapt2 || true)}"
    if [ -n "$AAPT2_OVERRIDE" ]; then
        GRADLE_ARGS+=("-Pandroid.aapt2FromMavenOverride=$AAPT2_OVERRIDE")
    fi
fi

# Build Rust core if rust-core exists
if [ -d "$ROOT_DIR/rust-core" ]; then
    echo "[morowGram] Building Rust core (arm64-v8a)..."
    cargo test --manifest-path "$ROOT_DIR/rust-core/Cargo.toml"
    cargo ndk -t arm64-v8a -P 26 -o "$ROOT_DIR/TMessagesProj/src/main/jniLibs" build --manifest-path "$ROOT_DIR/rust-core/Cargo.toml" --release
fi

echo "[morowGram] Running Gradle task: :TMessagesProj_AppStandalone:$TASK"
./gradlew ":TMessagesProj_AppStandalone:$TASK" "${GRADLE_ARGS[@]}"
