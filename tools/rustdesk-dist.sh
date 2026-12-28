#!/bin/sh
#
# Make the distfile of net/rustdesk that the sources of RustDesk do not have:
# the Dart packages and the generated bridge between Dart and Rust, which
# tools/rustdesk-bridge.sh writes.  It extracts over the sources.
#
# usage: rustdesk-dist.sh checkout flutter-sdk distfile
#
#   distfile	name of the .tar.xz file to create; it extracts to its name
#		without the suffix -dart.tar.xz

set -eu

if [ $# -ne 3 ]; then
	echo "usage: ${0##*/} checkout flutter-sdk distfile" >&2
	exit 64
fi

checkout=$(realpath "$1")
sdk=$(realpath "$2")
distfile=$(realpath "$(dirname "$3")")/$(basename "$3")
name=$(basename "$3" -dart.tar.xz)

work=$(mktemp -d "$(dirname "${distfile}")/rustdesk-dist.XXXXXX")
trap 'rm -rf "${work}"' EXIT
tree="${work}/${name}"
mkdir "${tree}" "${work}/home"

copy_bridge() {
	for file in src/bridge_generated.rs src/bridge_generated.io.rs \
	    flutter/lib/generated_bridge.dart \
	    flutter/lib/generated_bridge.freezed.dart; do
		mkdir -p "${tree}/$(dirname "${file}")"
		cp "${checkout}/${file}" "${tree}/${file}"
	done
}

# Resolve the packages in a copy, which needs no more than these two files.
fetch_packages() {
	mkdir "${work}/project"
	cp "${checkout}/flutter/pubspec.yaml" "${checkout}/flutter/pubspec.lock" \
	    "${work}/project"
	(cd "${work}/project" &&
	    HOME="${work}/home" PUB_CACHE="${tree}/pub-cache" \
	    "${sdk}/bin/dart" pub get --enforce-lockfile)
	rm -rf "${tree}/pub-cache/_temp" "${tree}/pub-cache/active_roots" \
	    "${tree}/pub-cache/log"
}

# Pub keeps the whole history of the packages that come from git repositories,
# which changes with each commit of upstream, and the date of each file.
# Without network it only needs the commit that is used, and in the clone the
# list of its packages.
reduce_repositories() {
	for clone in "${tree}"/pub-cache/git/*/.git; do
		commit=$(git -C "${clone}" rev-parse HEAD)
		mirror=$(git -C "${clone}" config remote.origin.url)
		url=$(git -C "${mirror}" config remote.origin.url)
		mirror="${tree}/pub-cache/git/cache/$(basename "${mirror}")"

		new="${work}/new.git"
		mkdir -p "${new}/objects/pack" "${new}/refs"
		git -C "${mirror}" rev-list --objects --no-walk "${commit}" |
		    cut -d ' ' -f 1 | sort |
		    git -C "${mirror}" pack-objects -q --window=0 --threads=1 \
		    "${new}/objects/pack/pack" > /dev/null
		echo "${commit}" > "${new}/HEAD"
		echo "${commit}" > "${new}/shallow"
		cat > "${new}/config" <<-EOF
			[core]
				repositoryformatversion = 0
				bare = true
			[remote "origin"]
				url = ${url}
		EOF
		rm -rf "${mirror}"
		mv "${new}" "${mirror}"
		find "${clone}" -mindepth 1 -maxdepth 1 ! -name pub-packages \
		    -exec rm -rf {} +
	done
	if grep -rlF "${work}" "${tree}"; then
		echo "${0##*/}: these files have the path of this build" >&2
		exit 1
	fi
}

# The packages bring hundreds of megabytes of examples, screenshots and tests,
# which their users do not compile.
prune_packages() {
	for hosted in "${tree}"/pub-cache/hosted/*; do
		rm -rf "${hosted}/.cache"
		for part in .dart_tool .github _out build doc doc_assets docs \
		    example extension integration_test screenshots test tool; do
			find "${hosted}" -mindepth 2 -maxdepth 2 -type d \
			    -name "${part}" -exec rm -rf {} +
		done
	done
}

pack() {
	date=$(git -C "${checkout}" log --max-count=1 --format=%cd \
	    --date=format-local:%Y%m%d%H%M.%S)
	find "${tree}" -exec touch -h -t "${date}" {} +
	(cd "${work}" && find "${name}" -print0 | sort -z |
	    tar --null --no-recursion --uid 0 --gid 0 --uname '' --gname '' \
	    --files-from - -cf -) | xz -T 0 -9 > "${distfile}"
}

copy_bridge
fetch_packages
reduce_repositories
prune_packages
pack
