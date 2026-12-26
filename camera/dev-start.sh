#!/bin/sh
# Runs camd from /tmp without touching the flash; a power cycle undoes it.
# The vendor drivers crash if the app is still alive while the UDC is unbound,
# or if the audio function is unlinked and linked again.
set -x
G=/sys/kernel/config/usb_gadget/g1
FFS=/dev/usb-ffs/camd

if pidof auvc-campan; then
    echo "stop auvc-campan first"
    exit 1
fi
cd "$G" || exit 1
echo "" > UDC
rm -f configs/c.1/mass_storage.0
mkdir -p functions/ffs.camd "$FFS"
mount -t functionfs camd "$FFS" || exit 1
ln -s functions/ffs.camd configs/c.1/ || exit 1
echo 1 > os_desc/use
echo 0xcd > os_desc/b_vendor_code
echo MSFT100 > os_desc/qw_sign
[ -e os_desc/c.1 ] || ln -s configs/c.1 os_desc/

setsid /tmp/camd "$FFS" > /tmp/camd.log 2>&1 < /dev/null &
sleep 1
ls /sys/class/udc > UDC
LD_PRELOAD=/usr/lib/libdebugger.so setsid auvc-campan > /dev/null 2>&1 < /dev/null &
