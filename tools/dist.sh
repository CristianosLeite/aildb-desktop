#!/bin/sh
# tools/dist.sh -- the installer of a release: make dist.
#
# The sources of the revision REV, the tag v<version> of Cargo.toml if
# there is one and HEAD otherwise, are taken out of git into
# build/dist/src. The engine is the revision of aildb that Cargo.lock
# has, which cargo fetches by the address and the tag of Cargo.toml.
# For each variant of VARIANTS the window and the command are built
# and packed as a payload; then the installer is built with the
# payloads in it and packed as the system takes one:
#
#   Linux    build/dist/aildb-installer-<version>-<machine>-linux.tar.gz
#   Windows  build/dist/aildb-installer-<version>-<machine>-windows.exe
#   macOS    build/dist/aildb-installer-<version>-<machine>-macos.dmg
#
# each with a .sha256 beside it. VARIANTS is "cpu vulkan" on Linux and
# Windows, "metal" on a Mac of Apple's processor and "cpu" on one of
# Intel's, unless it is named. The variant cuda is built when it is
# named: its payload is not in the installer but beside it,
# build/dist/aildb-payload-<version>-<machine>-<system>-cuda.tar.gz,
# and the installer fetches it from RELEASE_URL, the directory of the
# files of a release (the one of the tag v<version> of this
# repository on GitHub unless it is named), and compares its SHA-256.
# CUDA_LICENCE names the file of the agreement of NVIDIA that the
# installer shows for it.
#
# On Linux everything is built in a container (Containerfile), by
# podman or, where there is none, docker; CONTAINER names another
# command, and CUDA_BASE the image that has the toolkit of CUDA. So
# the executables need no newer C library than the one of that
# container. With NATIVE=1, and on every other system, they are
# built by the cargo of the machine, for the machine, with the
# toolkits it has, in the directory TARGET names, build/dist/target
# without it. On Windows a short one is named: the build of llama.cpp
# for Vulkan makes paths under it that the compiler of that system
# does not open beyond 260 characters.
set -eu

top=$(cd "$(dirname "$0")/.." && pwd)
cd "$top"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [ "$(sed -n 's/^version = "\(.*\)"/\1/p' installer/Cargo.toml | head -1)" != "$version" ]; then
	echo "dist: the installer and the window are not of one version" >&2
	exit 2
fi
if [ -z "${REV-}" ]; then
	REV=HEAD
	git rev-parse -q --verify "v$version^{commit}" >/dev/null 2>&1 && REV="v$version"
fi
revision=$(git rev-parse "$REV^{commit}")

case $(uname -s) in
	Linux) system=linux ;;
	Darwin) system=macos ;;
	MINGW* | MSYS* | CYGWIN*) system=windows ;;
	*) echo "dist: no name for the system $(uname -s)" >&2; exit 2 ;;
esac
machine=$(uname -m)
[ "$machine" = arm64 ] && machine=aarch64
suffix=
[ "$system" = windows ] && suffix=.exe
if [ -z "${VARIANTS-}" ]; then
	VARIANTS="cpu vulkan"
	if [ "$system" = macos ]; then
		VARIANTS=cpu
		[ "$machine" = aarch64 ] && VARIANTS=metal
	fi
fi
native=${NATIVE-}
[ "$system" = linux ] || native=1
container=${CONTAINER-}
if [ -z "$native" ] && [ -z "$container" ]; then
	container=docker
	command -v podman >/dev/null 2>&1 && container=podman
fi

# sha256sum where there is one, and shasum on macOS; both write the
# line that `sha256sum -c` reads
sum() {
	if command -v sha256sum >/dev/null 2>&1; then
		(cd "$(dirname "$1")" && sha256sum "$(basename "$1")" > "$(basename "$1").sha256")
	else
		(cd "$(dirname "$1")" && shasum -a 256 "$(basename "$1")" > "$(basename "$1").sha256")
	fi
}

dist=build/dist
rm -rf "$dist/src" "$dist/out" "$dist/pack"
mkdir -p "$dist/src/aildb-desktop" "$dist/src/payloads" "$dist/out" "$dist/pack"
git archive "$revision" | tar -x -C "$dist/src/aildb-desktop"
# the sources have no git by now: the program says this revision of
# itself (build.rs)
echo "$revision" > "$dist/src/aildb-desktop/REVISION"
echo "$revision" > "$dist/src.revision"
src=$top/$dist/src/aildb-desktop
# one directory for every build of the machine, whatever a
# configuration of cargo above the sources names
CARGO_TARGET_DIR=${TARGET-$top/$dist/target}
export CARGO_TARGET_DIR

cuda_name=aildb-payload-$version-$machine-$system-cuda.tar.gz
rm -f "$dist/$cuda_name" "$dist/$cuda_name.sha256"
cuda_url= cuda_sha256= cuda_bytes= cuda_licence=
# what every variant has: the engine of texts and images, the engine
# of speech and the decoders of video, the features of the usual build
usual=llama,whisper,video
for variant in $VARIANTS; do
	case $variant in
		cpu) features=$usual ;;
		vulkan | cuda | metal) features=$usual,$variant ;;
		*) echo "dist: no variant $variant" >&2; exit 2 ;;
	esac
	out=$dist/out/$variant
	mkdir -p "$out"
	if [ -z "$native" ]; then
		set -- --build-arg "FEATURES=$features"
		[ "$variant" = vulkan ] && set -- "$@" --build-arg WITH=vulkan
		[ "$variant" = cuda ] && set -- "$@" --build-arg \
			"BASE=${CUDA_BASE-docker.io/nvidia/cuda:13.3.1-devel-rockylinux8}"
		"$container" build -f "$src/Containerfile" --target payload "$@" \
			--output "type=local,dest=$out" "$dist/src"
		built="the container of Containerfile, by $container"
	else
		(cd "$src" && cargo build --release --locked --no-default-features \
			--features "$features" \
			-p aildb-desktop -p aildb --bin aildb-desktop --bin aildb)
		cp "$CARGO_TARGET_DIR/release/aildb-desktop$suffix" \
			"$CARGO_TARGET_DIR/release/aildb$suffix" "$out/"
		# on Windows the libraries of CUDA are beside the executables
		# that load them
		if [ "$variant" = cuda ] && [ "$system" = windows ]; then
			find "$CUDA_PATH" -name 'cudart64_*.dll' -o -name 'cublas64_*.dll' \
				-o -name 'cublasLt64_*.dll' | while read -r dll; do
				cp "$dll" "$out/"
			done
		fi
		built="$(rustc --version), on the machine"
	fi
	cp "$src/LICENSE" "$src/NOTICE" "$out/"
	chmod 755 "$out/aildb-desktop$suffix" "$out/aildb$suffix"
	{
		echo "aildb-desktop $version, the variant $variant"
		echo "revision $revision"
		# the engine as Cargo.lock has it: its version, and the
		# revision at the end of its source
		sed -n '/^name = "aildb"$/{n;s/^version = "\(.*\)"/aildb \1/;h;n;s/^source = ".*#\(.*\)"/revision \1/;H;x;s/\n/, /p;}' "$src/Cargo.lock"
		echo "built for $machine-$system by $built"
		echo "features $features"
		sed -n '/^name = "llama-cpp-sys-2"/{n;s/^version = "\(.*\)"/llama-cpp-sys-2 \1/p;}' "$src/Cargo.lock"
	} > "$out/BUILD"
	# the files at the top of the archive, by their names
	if [ "$variant" = cuda ]; then
		(cd "$out" && tar -czf - -- *) >"$top/$dist/$cuda_name"
		sum "$dist/$cuda_name"
		cuda_url=${RELEASE_URL-https://github.com/nighttware/aildb-desktop/releases/download/v$version}/$cuda_name
		cuda_sha256=$(cut -d ' ' -f 1 "$dist/$cuda_name.sha256")
		cuda_bytes=$(wc -c < "$dist/$cuda_name" | tr -d ' ')
		if [ -n "${CUDA_LICENCE-}" ]; then
			cp "$CUDA_LICENCE" "$dist/src/payloads/CUDA-LICENCE"
			cuda_licence=CUDA-LICENCE
		fi
	else
		(cd "$out" && tar -czf - -- *) >"$top/$dist/src/payloads/$variant.tar.gz"
	fi
done

out=$dist/out/installer
mkdir -p "$out"
if [ -z "$native" ]; then
	"$container" build -f "$src/Containerfile" --target installer \
		--build-arg "CUDA_URL=$cuda_url" --build-arg "CUDA_SHA256=$cuda_sha256" \
		--build-arg "CUDA_BYTES=$cuda_bytes" \
		--build-arg "CUDA_LICENCE=${cuda_licence:+/src/payloads/$cuda_licence}" \
		--output "type=local,dest=$out" "$dist/src"
else
	(cd "$src" && AILDB_PAYLOAD_DIR=$top/$dist/src/payloads AILDB_CUDA_URL=$cuda_url \
		AILDB_CUDA_SHA256=$cuda_sha256 AILDB_CUDA_BYTES=$cuda_bytes \
		AILDB_CUDA_LICENCE=${cuda_licence:+$top/$dist/src/payloads/$cuda_licence} \
		cargo build --release --locked -p aildb-installer)
	cp "$CARGO_TARGET_DIR/release/aildb-installer$suffix" "$out/"
fi
chmod 755 "$out/aildb-installer$suffix"

name=aildb-installer-$version-$machine-$system
rm -f "$dist/$name".*
case $system in
	linux)
		mkdir "$dist/pack/$name"
		cp "$out/aildb-installer" "$src/LICENSE" "$src/NOTICE" "$dist/pack/$name/"
		tar -C "$dist/pack" -czf "$dist/$name.tar.gz" "$name"
		file=$dist/$name.tar.gz
		;;
	windows)
		cp "$out/aildb-installer.exe" "$dist/$name.exe"
		file=$dist/$name.exe
		;;
	macos)
		# an application that is the installer, in an image of a disk
		app="$dist/pack/dmg/Install aildb.app/Contents"
		mkdir -p "$app/MacOS"
		cp "$out/aildb-installer" "$app/MacOS/"
		cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>Install aildb</string>
	<key>CFBundleIdentifier</key>
	<string>io.github.cristianosleite.aildb-installer</string>
	<key>CFBundleExecutable</key>
	<string>aildb-installer</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleShortVersionString</key>
	<string>$version</string>
	<key>CFBundleVersion</key>
	<string>$version</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
PLIST
		cp "$src/LICENSE" "$src/NOTICE" "$dist/pack/dmg/"
		hdiutil create -volname "aildb $version" -srcfolder "$dist/pack/dmg" \
			-ov -format UDZO "$dist/$name.dmg"
		file=$dist/$name.dmg
		;;
esac
sum "$file"
echo "$file"
