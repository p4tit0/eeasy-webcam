#!/usr/bin/env bash
# Builds the camera system image with the boot hook from a copy of the original
# system partition. Nothing is written to the camera.
# Usage: build-rootfs.sh ORIGINAL_SQUASHFS OUTPUT_DIRECTORY
set -euo pipefail
[ $# -eq 2 ] || { echo "usage: $0 ORIGINAL_SQUASHFS OUTPUT_DIRECTORY" >&2; exit 2; }
original=$(realpath "$1")
mkdir -p "$2"
output=$(realpath "$2")
docker run --rm -i \
    -v "$original:/in/p2.img:ro" \
    -v "$output:/out" \
    -e OWNER="$(id -u):$(id -g)" \
    debian:stable-slim bash -s <<'CONTAINER'
set -euo pipefail
apt-get update -qq && apt-get install -qq -y squashfs-tools >/dev/null
mkdir /work
unsquashfs -q -n -d /work/root /in/p2.img
cd /work

script=root/etc/init.d/S70app_start
cp -p "$script" S70.original
hook='
/^    auvc-campan &$/ {
    print "    # Cleared before running, so a power cycle always brings the stock app back."
    print "    if [ -f /data/custom/boot-once ] && rm /data/custom/boot-once; then"
    print "        sync"
    print "        sh /data/custom/start.sh &"
    print "    else"
    print "        auvc-campan &"
    print "    fi"
    hooked++
    next
}
{ print }
END { exit hooked != 1 }
'
awk "$hook" S70.original >"$script"
touch -r S70.original "$script"
diff -u S70.original "$script" || true

mksquashfs root /out/rootfs-hook.squashfs -noappend -comp xz -b 131072 -quiet -no-progress
unsquashfs -q -n -d /work/check /out/rootfs-hook.squashfs

list() { unsquashfs -lln "$1" | awk '{$3=""; $4=""; $5=""; print}' | sort; }
echo "== entries that differ in type, mode, owner or link target"
diff <(list /in/p2.img) <(list /out/rootfs-hook.squashfs) || true
echo "== files that differ in content"
sums() { (cd "$1" && find . -type f -print0 | sort -z | xargs -0 sha256sum); }
diff <(sums root) <(sums check) || true
diff <(sums check) <(unsquashfs -q -n -d /work/orig /in/p2.img >/dev/null && sums orig) || true
echo "entries: $(list /in/p2.img | wc -l) original, $(list /out/rootfs-hook.squashfs | wc -l) new"
chown "$OWNER" /out/rootfs-hook.squashfs
CONTAINER
ls -l "$output/rootfs-hook.squashfs"
