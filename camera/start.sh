#!/bin/sh
# Installed as /data/custom/start.sh, see docs/boot-hook.md.
# Takes USB over from the boot gadget and offers a RAM disk to upload files.
unset LD_PRELOAD
exec >/tmp/start.log 2>&1
set -x
echo >/sys/kernel/config/usb_gadget/g1/UDC
dd if=/dev/zero of=/tmp/x.img bs=1M count=4
cp /data/custom/gadget.sh /tmp/
sh /tmp/gadget.sh disk
