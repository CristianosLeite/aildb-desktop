#!/bin/sh
# tools/dist-check.sh [ARCHIVE] -- the installer of make dist for
# Linux run where there is no Rust, no git and no network: make
# dist-check.
#
# The archive is checked against its .sha256 and unpacked, and a
# container of IMAGE without a network has its installer say what it
# is and what it finds, install the variant of the processor for a
# user whose home is empty, and take it away again. In between, the
# installed command builds an index, checks it and searches it, with
# the score that is expected, the window says its version, and both
# are found by the links. After the removal the home is to be empty.
# IMAGE is almalinux:8 unless it is named, the oldest system the
# executables are built for. With MODEL=FILE the installation names
# that model to the window, and the command indexes a directory with
# it and searches it in words.
#
# podman runs the container or, where there is none, docker; CONTAINER
# names another command.
set -eu

top=$(cd "$(dirname "$0")/.." && pwd)
cd "$top"
archive=${1-}
[ -n "$archive" ] || archive=$(ls build/dist/aildb-installer-*-linux.tar.gz | head -1)
image=${IMAGE-docker.io/library/almalinux:8}
container=${CONTAINER-}
if [ -z "$container" ]; then
	container=docker
	command -v podman >/dev/null 2>&1 && container=podman
fi

(cd "$(dirname "$archive")" && sha256sum -c "$(basename "$archive").sha256")
work=$(mktemp -d "${TMPDIR:-/tmp}/aildb-dist-check.XXXXXX")
trap 'rm -rf "$work"' EXIT
chmod 755 "$work"
tar -xzf "$archive" -C "$work"
dir=$(ls "$work")
for f in aildb-installer LICENSE NOTICE; do
	[ -f "$work/$dir/$f" ] || { echo "dist-check: the archive has no $f" >&2; exit 1; }
done

cat > "$work/records.jsonl" <<'RECORDS'
{"name":"east","vector":[1,0,0],"fields":{"n":1},"data":"the east"}
{"name":"north","vector":[0,1,0],"fields":{"n":2},"data":"the north"}
{"name":"up","vector":[0,0,1],"fields":{"n":3},"data":"up"}
RECORDS
mkdir "$work/docs"
printf 'A zebra has stripes.\n' > "$work/docs/animals.txt"
printf 'A hammer drives a nail.\n' > "$work/docs/tools.txt"
model=--no-model
if [ -n "${MODEL-}" ]; then
	cp "$MODEL" "$work/model.gguf"
	model="--model /check/model.gguf"
fi
cat > "$work/run.sh" <<RUN
set -eu
export HOME=/check/home
mkdir "\$HOME"
cd /check
i=/check/$dir/aildb-installer
"\$i" --version
"\$i" --detect
"\$i" --licences | head -3
# nothing without the agreement
if "\$i" --silent --variant cpu --no-model; then exit 1; fi
[ -z "\$(ls -A "\$HOME")" ]
"\$i" --silent --accept-licences --variant cpu $model
files=\$HOME/.local/share/aildb
cat "\$files/BUILD"
for f in aildb aildb-desktop aildb-installer LICENSE NOTICE THIRD-PARTY installed.json; do
	[ -f "\$files/\$f" ]
done
a=\$HOME/.local/bin/aildb
"\$a" --version
"\$HOME/.local/bin/aildb-desktop" --version
"\$a" devices
ldd "\$files/aildb-desktop" | grep -E 'libc\.so|libstdc' || true
"\$a" build i.aildb -r records.jsonl --int8
"\$a" check i.aildb
"\$a" search i.aildb -x 0.1,0.9,0.2 -k 2 | tee got
grep -q '"score":0.970495,"name":"north"' got
if [ -f model.gguf ]; then
	grep -q '"file": "/check/model.gguf"' "\$HOME/.config/aildb/gui.json"
	"\$a" index docs -m /check/model.gguf \
		--document-prefix "search_document: " --query-prefix "search_query: "
	"\$a" search docs --text 'an animal with stripes' -k 1 | tee found
	grep -q '"name":"animals.txt:1-1"' found
fi
"\$files/aildb-installer" --uninstall --silent
# the settings of the window are the user's and stay
rm -rf "\$HOME/.config"
left=\$(find "\$HOME" -mindepth 1)
[ -z "\$left" ] || { echo "left after the removal: \$left" >&2; exit 1; }
echo "dist-check: $dir installed and removed in $image"
RUN
"$container" run --rm --network none -v "$work:/check:Z" "$image" sh /check/run.sh
