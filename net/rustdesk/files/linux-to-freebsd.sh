#!/bin/sh
#
# Make Rust crates treat FreeBSD like Linux: rewrite the target_os conditions
# and drop the vendored checksums of the changed crates.
#
# usage: linux-to-freebsd.sh crate-directory...

set -eu

if [ $# -eq 0 ]; then
	echo "usage: ${0##*/} crate-directory..." >&2
	exit 64
fi

# The quotes are escaped in the manifests that cargo normalized.
linux='target_os *= *(\\?")linux\\?"'
both='any(target_os = \1linux\1, target_os = \1freebsd\1)'
freebsd='target_os = \\?"freebsd'

for crate in "$@"; do
	find "${crate}" -type f \( -name '*.rs' -o -name Cargo.toml \) \
	    -exec grep -lE "${linux}" {} + |
	while IFS= read -r file; do
		# Skip conditions that already name FreeBSD.
		sed -i '' -E "/${freebsd}/!s/${linux}/${both}/g" "${file}"
	done
	if [ -f "${crate}/.cargo-checksum.json" ]; then
		sed -i '' -E 's/"files":\{[^}]*\}/"files":{}/' \
		    "${crate}/.cargo-checksum.json"
	fi
done
