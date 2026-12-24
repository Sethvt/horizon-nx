#!/usr/bin/env bash
# Builds Always and Forever's APK (arm64) from the repository root:
#   bash packaging/android/build_apk.sh
# Needs the Android SDK (ANDROID_HOME) with build-tools and a platform, the NDK
# (ANDROID_NDK_HOME), a JDK, Rust with the aarch64-linux-android target and rust-src,
# and cargo-ndk. GitHub's runners have all of it (.github/workflows/android.yml).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
PKG=packaging/android
SDK=${ANDROID_HOME:-${ANDROID_SDK_ROOT:?set ANDROID_HOME}}
NDK=${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME}
BT=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)
PLATFORM=$(ls -d "$SDK"/platforms/android-* | sort -V | tail -1)/android.jar
PROFILE=${PROFILE:-fast}
VERSION_CODE=${VERSION_CODE:-1}
VERSION_NAME=${VERSION_NAME:-0.1.$VERSION_CODE}
OUT=target/apk
rm -rf "$OUT"
mkdir -p "$OUT/classes" "$OUT/dex" "$OUT/gen" "$OUT/lib/arm64-v8a"

echo "== the game library"
# Thread locals as real (emulated) TLS, not pthread keys: bionic gives a process only 128 keys and
# the game with its mod runtime outgrows them (Starling's build_apk.py says why). That needs the std
# built with the game (-Zbuild-std, rust-src) and the NDK's compiler runtime for __emutls_get_address.
BUILTINS=$(ls "$NDK"/toolchains/llvm/prebuilt/linux-x86_64/lib/clang/*/lib/linux/libclang_rt.builtins-aarch64-android.a | sort -V | tail -1)
export RUSTFLAGS="-Z has-thread-local=yes -C link-arg=$BUILTINS -C link-arg=-Wl,-z,max-page-size=16384"
export RUSTC_BOOTSTRAP=1
export HORIZON_GAME_BUILD_ID=${HORIZON_GAME_BUILD_ID:-always-and-forever-android}
cargo ndk -t arm64-v8a --platform 28 build -Zbuild-std=std,panic_unwind --profile "$PROFILE" -p horizon-android
cp "target/aarch64-linux-android/$PROFILE/libhorizon_android.so" "$OUT/lib/arm64-v8a/"
"$NDK"/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip --strip-debug "$OUT/lib/arm64-v8a/libhorizon_android.so"
SHARED="$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so"
[ -f "$SHARED" ] && cp "$SHARED" "$OUT/lib/arm64-v8a/"

echo "== resources and manifest"
"$BT/aapt2" compile --dir "$PKG/res" -o "$OUT/res.zip"
"$BT/aapt2" link -o "$OUT/base.apk" -I "$PLATFORM" \
  --manifest "$PKG/AndroidManifest.xml" \
  --min-sdk-version 28 --target-sdk-version 34 \
  --version-code "$VERSION_CODE" --version-name "$VERSION_NAME" \
  --java "$OUT/gen" "$OUT/res.zip"

echo "== the launcher screen (Java: every class in packaging/android/java, framework only)"
javac -nowarn -source 8 -target 8 -encoding UTF-8 -classpath "$PLATFORM" -d "$OUT/classes" \
  $(find "$OUT/gen" "$PKG/java" -name '*.java')
"$BT/d8" --release --min-api 28 --lib "$PLATFORM" --output "$OUT/dex" $(find "$OUT/classes" -name '*.class')

echo "== the APK"
cp "$OUT/base.apk" "$OUT/unsigned.apk"
(cd "$OUT/dex" && zip -q -j ../unsigned.apk classes.dex)
(cd "$OUT" && zip -q -r unsigned.apk lib)
"$BT/zipalign" -f -p 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"
"$BT/apksigner" sign --ks "$PKG/love-key.p12" --ks-type PKCS12 --ks-key-alias love \
  --ks-pass pass:alwaysandforever --key-pass pass:alwaysandforever \
  --out "$OUT/always-and-forever.apk" "$OUT/aligned.apk"
"$BT/apksigner" verify "$OUT/always-and-forever.apk"
ls -l "$OUT/always-and-forever.apk"
