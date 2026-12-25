#!/usr/bin/env bash
# Builds the release APK for arm64 phones and checks what is inside.
# With --bundle it also makes the App Bundle for Google Play, from the same build.
#
# Needs FITNESS_API_URL, FITNESS_AUTH_URL (both https) and FITNESS_GOOGLE_CLIENT_ID. They end up in the app.
# FITNESS_POLICY_URL is the public address of the privacy policy. A bundle needs it.
# FITNESS_LAST_VERSION_CODE is the version code that people already have. The new one must be higher.
# To sign it, also set FITNESS_KEYSTORE (a file outside this repository), FITNESS_KEYSTORE_PASSWORD and
# FITNESS_KEY_ALIAS, and FITNESS_KEY_PASSWORD if the key has its own. Without a keystore the APK stays unsigned
# and cannot be installed.
set -euo pipefail
cd "$(dirname "$0")/.."

bundle=
case "${1:-}" in
  "") ;;
  --bundle) bundle=yes ;;
  *) echo "usage: $0 [--bundle]" >&2; exit 1 ;;
esac
for name in FITNESS_API_URL FITNESS_AUTH_URL FITNESS_GOOGLE_CLIENT_ID ${bundle:+FITNESS_POLICY_URL} \
  ${FITNESS_KEYSTORE:+FITNESS_KEYSTORE_PASSWORD FITNESS_KEY_ALIAS}; do
  [ -n "${!name:-}" ] || { echo "$name is not set" >&2; exit 1; }
done
[ -z "${FITNESS_KEYSTORE:-}" ] || [ -f "$FITNESS_KEYSTORE" ] || { echo "The keystore does not exist" >&2; exit 1; }
for url in "$FITNESS_API_URL" "$FITNESS_AUTH_URL" ${FITNESS_POLICY_URL:+"$FITNESS_POLICY_URL"}; do
  [[ "$url" == https://?* ]] || { echo "The addresses must use https" >&2; exit 1; }
done
# Only apksigner may see the passwords, not the programs of the build.
export -n FITNESS_KEYSTORE_PASSWORD FITNESS_KEY_PASSWORD
unset FITNESS_DEV_ISSUER

# nvm does not work with the strict settings.
set +eu
source scripts/env.sh
set -eu
tools="$ANDROID_HOME/build-tools/37.0.0"
out=apps/mobile/src-tauri/gen/android/app/build/outputs/apk/universal/release
unsigned="$out/app-universal-release-unsigned.apk"
signed="$out/fitnesscircle.apk"
made=apps/mobile/src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab
signed_bundle="$(dirname "$made")/fitnesscircle.aab"
rm -f "$unsigned" "$signed" "$made" "$signed_bundle"

# Otherwise the library contains the path of the home folder.
RUSTFLAGS="--remap-path-prefix=$HOME=/home" pnpm tauri android build --apk ${bundle:+--aab} --target aarch64 --ci

inside="$(mktemp -d)"
trap 'rm -rf "$inside"' EXIT
# Everything in one file: some names inside differ only in upper and lower case, which macOS cannot keep apart.
unzip -p "$unsigned" > "$inside/all"
unzip -p "$unsigned" lib/arm64-v8a/libfitness_app_lib.so > "$inside/library.so"
if grep -qaF -e "$HOME" "$inside/all"; then
  echo "The APK contains the path of the home folder" >&2; exit 1
fi
if grep -qaF -e dev-id-token "$inside/all"; then
  echo "The APK contains the stand-in for Google" >&2; exit 1
fi
# Port 1420 is in the settings of Tauri for the development of the interface. A release does not use it.
if grep -aoE -e 'PRIVATE KEY-----[^"]{0,4}MI|https?://(localhost|127\.0\.0\.1)[:/][0-9]*' "$inside/all" |
  grep -qv ':1420$'; then
  echo "The APK contains a private key or an address of a development computer" >&2; exit 1
fi
# Only our own parts. Libraries name their authors.
unzip -p "$unsigned" 'assets/*' resources.arsc > "$inside/own"
if grep -qaE -e '[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+\.(com|vn|net|org|io)' "$inside/own"; then
  echo "The APK contains an email address" >&2; exit 1
fi
"$tools/aapt2" dump xmltree --file AndroidManifest.xml "$unsigned" |
  python3 -I scripts/check-release-manifest.py scripts/android-permissions.txt "${FITNESS_LAST_VERSION_CODE:-}"
sections="$("$NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-readelf -S "$inside/library.so")"
if [[ "$sections" =~ \.symtab|\.debug_ ]]; then
  echo "The library contains its symbol table" >&2; exit 1
fi
"$tools/zipalign" -c -P 16 4 "$unsigned" || { echo "The APK is not aligned to 16 KB" >&2; exit 1; }
echo "Size: $(($(stat -f %z "$unsigned" 2>/dev/null || stat -c %s "$unsigned") / 1000000)) MB"

if [ -z "${FITNESS_KEYSTORE:-}" ]; then
  echo "Not signed: $unsigned"
  exit
fi
FITNESS_KEYSTORE_PASSWORD="$FITNESS_KEYSTORE_PASSWORD" \
  FITNESS_KEY_PASSWORD="${FITNESS_KEY_PASSWORD:-$FITNESS_KEYSTORE_PASSWORD}" \
  "$tools/apksigner" sign --ks "$FITNESS_KEYSTORE" --ks-key-alias "$FITNESS_KEY_ALIAS" \
  --ks-pass env:FITNESS_KEYSTORE_PASSWORD --key-pass env:FITNESS_KEY_PASSWORD --out "$signed" "$unsigned"
"$tools/apksigner" verify "$signed"
echo "Signed: $signed"
if [ -n "$bundle" ]; then
  FITNESS_KEYSTORE_PASSWORD="$FITNESS_KEYSTORE_PASSWORD" \
    FITNESS_KEY_PASSWORD="${FITNESS_KEY_PASSWORD:-$FITNESS_KEYSTORE_PASSWORD}" \
    jarsigner -keystore "$FITNESS_KEYSTORE" -storepass:env FITNESS_KEYSTORE_PASSWORD \
    -keypass:env FITNESS_KEY_PASSWORD -signedjar "$signed_bundle" "$made" "$FITNESS_KEY_ALIAS" > /dev/null
  jarsigner -verify "$signed_bundle" > /dev/null
  echo "Signed for Google Play: $signed_bundle"
fi
