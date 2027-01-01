#!/bin/bash
# This phase runs for every build. Cargo tracks the shared gpui/src modules too.
set -euo pipefail
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
cd "$SRCROOT/../rust"

target_dir="$TARGET_TEMP_DIR/ddmonitor-cargo"
profile=release
output=release
if [[ "$CONFIGURATION" == Debug* ]]; then
  profile=dev
  output=debug
fi

archives=()
for arch in $ARCHS; do
  case "$PLATFORM_NAME/$arch" in
    iphoneos/arm64)        triple=aarch64-apple-ios ;;
    iphonesimulator/arm64) triple=aarch64-apple-ios-sim ;;
    iphonesimulator/x86_64) triple=x86_64-apple-ios ;;
    *) echo "error: Unsupported DD Monitor target: $PLATFORM_NAME/$arch" >&2; exit 1 ;;
  esac
  cargo rustc --locked --lib --crate-type staticlib --manifest-path "$PWD/Cargo.toml" \
    --profile "$profile" --target "$triple" --target-dir "$target_dir"
  archives+=("$target_dir/$triple/$output/libddmonitor_core.a")
done

if [[ ${#archives[@]} == 1 ]]; then
  cp "${archives[0]}" "$SCRIPT_OUTPUT_FILE_0"
else
  xcrun lipo -create "${archives[@]}" -output "$SCRIPT_OUTPUT_FILE_0"
fi
