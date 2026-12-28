#!/bin/sh
#
# Generate the Rust and Dart sides of the bridge of RustDesk, like its
# .github/workflows/bridge.yml.  It needs flutter_rust_bridge_codegen, of the
# version in that file, in the PATH.
#
# usage: rustdesk-bridge.sh checkout flutter-sdk

set -eu

if [ $# -ne 2 ]; then
	echo "usage: ${0##*/} checkout flutter-sdk" >&2
	exit 64
fi

sdk=$(realpath "$2")
cd "$1"

(cd flutter && "${sdk}/bin/flutter" pub get --enforce-lockfile)
PATH="${sdk}/bin:${PATH}" flutter_rust_bridge_codegen \
    --llvm-path "${LLVM_PREFIX:-/usr/local/llvm19}" \
    --rust-input ./src/flutter_ffi.rs \
    --dart-output ./flutter/lib/generated_bridge.dart \
    --c-output ./flutter/macos/Runner/bridge_generated.h
