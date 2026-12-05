#!/usr/bin/env bash
# Build libmorow_core.so for Android arm64-v8a and stage it into the app's jniLibs.
#
# Works on Termux (host triple already aarch64-linux-android) and on Linux/CI (uses NDK clang).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

TARGET="aarch64-linux-android"
ABI="arm64-v8a"
API="${MOROW_API:-26}"
FEATURES="${MOROW_RUST_FEATURES:-jni-bridge,net}"
OUT_DIR="TMessagesProj/src/main/jniLibs/${ABI}"

# Ensure the rust target is installed when rustup is available.
if command -v rustup >/dev/null 2>&1; then
  rustup target add "$TARGET" >/dev/null 2>&1 || true
fi

is_termux() {
  [ -n "${TERMUX_VERSION:-}" ] || [ -d "/data/data/com.termux/files/usr" ]
}

if is_termux; then
  echo "[rust] Termux host: building for ${TARGET} with system linker"
else
  # Locate NDK for cross-linking from a desktop/CI host.
  NDK="${ANDROID_NDK_HOME:-}"
  if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
    SDK="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$HOME/Android/Sdk}}"
    NDK="$(find "$SDK/ndk" -maxdepth 1 -mindepth 1 -type d 2>/dev/null | sort -V | tail -1 || true)"
  fi
  if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
    echo "[rust] ERROR: Android NDK not found. Set ANDROID_NDK_HOME." >&2
    exit 1
  fi
  HOST_TAG="linux-x86_64"
  BIN="$NDK/toolchains/llvm/prebuilt/$HOST_TAG/bin"
  CLANG="$BIN/${TARGET}${API}-clang"
  if [ ! -x "$CLANG" ]; then
    echo "[rust] ERROR: clang not found at $CLANG" >&2
    exit 1
  fi
  echo "[rust] Using NDK: $NDK"
  # Env var names cannot contain '-' in POSIX shells; the cc-rs crate reads the
  # underscore form (target triple with '-' -> '_'), so only these are needed.
  export "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$CLANG"
  export "CC_aarch64_linux_android=$CLANG"
  export "AR_aarch64_linux_android=$BIN/llvm-ar"
  export "RANLIB_aarch64_linux_android=$BIN/llvm-ranlib"
fi

echo "[rust] cargo build --release --target $TARGET --features $FEATURES"
cargo build --manifest-path rust-core/Cargo.toml --release --target "$TARGET" --features "$FEATURES" ${MOROW_CARGO_ARGS:-}

SO="rust-core/target/$TARGET/release/libmorow_core.so"
if [ ! -f "$SO" ]; then
  echo "[rust] ERROR: expected $SO" >&2
  exit 1
fi
mkdir -p "$OUT_DIR"
cp "$SO" "$OUT_DIR/libmorow_core.so"
echo "[rust] Staged $(du -h "$OUT_DIR/libmorow_core.so" | cut -f1) -> $OUT_DIR/libmorow_core.so"
