#!/bin/sh
# Runs camd from /tmp without touching the flash; a power cycle undoes it.
set -x
G=/sys/kernel/config/usb_gadget/g1
FFS=/dev/usb-ffs/camd

killall auvc-campan
sleep 2
cd "$G" || exit 1
echo "" > UDC
rm -f configs/c.1/mass_storage.0
mkdir -p functions/ffs.camd "$FFS"
mount -t functionfs camd "$FFS"
for link in uvc.0 uac1_mic.0 ffs.camd; do
    [ -e "configs/c.1/$link" ] || ln -s "functions/$link" configs/c.1/
done
echo 1 > os_desc/use
echo 0xcd > os_desc/b_vendor_code
echo MSFT100 > os_desc/qw_sign
[ -e os_desc/c.1 ] || ln -s configs/c.1 os_desc/

setsid /tmp/camd "$FFS" > /tmp/camd.log 2>&1 < /dev/null &
sleep 1
ls /sys/class/udc > UDC
LD_PRELOAD=/usr/lib/libdebugger.so setsid auvc-campan > /dev/null 2>&1 < /dev/null &
