#!/bin/sh
# Usage: gadget.sh webcam PROGRAM [ARGS...] | gadget.sh disk
# Switches gadget g2 between an MJPEG webcam and a RAM disk used to upload files.
# USB must already be taken over from the vendor application, see docs/usb-takeover.md.
set -eu

G=/sys/kernel/config/usb_gadget/g2
DRIVER=/sys/bus/platform/drivers/lb_hdc
UDC=lb_hdc.0
PID_FILE=/tmp/gadget.pid
DISK=/tmp/x.img
CONTROL=/dev/usb-ffs/ctl
NODE_FILE=/tmp/uvc.node
READY_FILE=/tmp/control.ready

release() {
    if [ -f $PID_FILE ]; then
        kill -9 "$(cat $PID_FILE)" 2>/dev/null || true
        rm $PID_FILE
        sleep 1
    fi
    echo >UDC 2>/dev/null || true
    # Reloading with a gadget still bound leaves the controller unregistered.
    if cat /sys/kernel/config/usb_gadget/*/UDC | grep -q .; then
        echo "a gadget is still bound" >&2
        exit 1
    fi
    # A closed video function leaves the controller deactivated until the driver is reloaded.
    echo $UDC >$DRIVER/unbind
    sleep 1
    echo $UDC >$DRIVER/bind
    sleep 1
    rm -f configs/c.1/uvc.* configs/c.1/mass_storage.* configs/c.1/ffs.* os_desc/c.1
    umount $CONTROL 2>/dev/null || true
    rm -f $NODE_FILE $READY_FILE
}

frame() {
    dir=$function/streaming/mjpeg/m/${2}p
    mkdir -p "$dir"
    echo "$1" >"$dir/wWidth"
    echo "$2" >"$dir/wHeight"
    echo "$3" >"$dir/bFrameIndex"
    echo $(($1 * $2 * 3 / 2)) >"$dir/dwMaxVideoFrameBufferSize"
    echo $(($1 * $2 * 2)) >"$dir/dwMinBitRate"
    echo $(($1 * $2 * 8)) >"$dir/dwMaxBitRate"
    echo 400000 >"$dir/dwDefaultFrameInterval"
    printf '400000\n666666\n' >"$dir/dwFrameInterval"
}

webcam() {
    index=2
    while [ -d functions/uvc.$index ]; do index=$((index + 1)); done
    function=$G/functions/uvc.$index
    # An unbound video function cannot be bound again, so each run creates one.
    mkdir "$function" "$function/streaming/header/h"
    frame 1280 720 1
    frame 1920 1080 2
    frame 2560 1440 3
    echo 2 >"$function/streaming/mjpeg/m/bDefaultFrameIndex"
    ln -s "$function/streaming/mjpeg/m" "$function/streaming/header/h"
    ln -s "$function/streaming/header/h" "$function/streaming/class/fs"
    ln -s "$function/streaming/header/h" "$function/streaming/class/hs"
    mkdir -p "$function/control/header/h"
    ln -s "$function/control/header/h" "$function/control/class/fs"
    ln -s "$function/control/header/h" "$function/control/class/ss"
    echo 3072 >"$function/streaming_maxpacket"
    ln -s functions/uvc.$index configs/c.1
}

# The vendor interface for the PC application, with what Windows needs to use it.
control() {
    mkdir -p functions/ffs.ctl $CONTROL
    mount -t functionfs ctl $CONTROL
    ln -s functions/ffs.ctl configs/c.1
    echo 1 >os_desc/use
    echo 0xcd >os_desc/b_vendor_code
    echo MSFT100 >os_desc/qw_sign
    ln -s configs/c.1 os_desc/c.1
}

if pidof auvc-campan >/dev/null; then
    echo "auvc-campan is running, take over USB first" >&2
    exit 1
fi

mode=$1
shift
mkdir -p $G
cd $G
mkdir -p strings/0x409 configs/c.1
echo 0x1d6b >idVendor
echo 0x0102 >idProduct
# Windows caches descriptors by this number.
echo 0x0200 >bcdDevice
echo eeasy-webcam >strings/0x409/product
echo 0123456789 >strings/0x409/serialnumber
echo 500 >configs/c.1/MaxPower
release

case $mode in
disk)
    echo 0 >os_desc/use
    echo 0 >bDeviceClass
    echo 0 >bDeviceSubClass
    echo 0 >bDeviceProtocol
    mkdir -p functions/mass_storage.1
    echo $DISK >functions/mass_storage.1/lun.0/file
    ln -s functions/mass_storage.1 configs/c.1
    echo $UDC >UDC
    ;;
webcam)
    echo 0xEF >bDeviceClass
    echo 0x02 >bDeviceSubClass
    echo 0x01 >bDeviceProtocol
    before=$(ls /sys/class/video4linux)
    webcam
    control
    CONTROL_DIR=$CONTROL READY_FILE=$READY_FILE UVC_NODE_FILE=$NODE_FILE "$@" >/tmp/program.log 2>&1 &
    echo $! >$PID_FILE
    # Bound only once: a second attempt breaks the video function in this driver.
    tries=0
    until [ -f $READY_FILE ]; do
        tries=$((tries + 1))
        [ $tries -lt 10 ] || exit 1
        sleep 1
    done
    echo $UDC >UDC
    for entry in /sys/class/video4linux/video*; do
        name=${entry##*/}
        case " $(echo $before) " in *" $name "*) continue ;; esac
        node=/dev/$name
        rm -f "$node"
        mknod "$node" c $(tr : ' ' <"$entry/dev")
        echo "$node" >$NODE_FILE.new
        mv $NODE_FILE.new $NODE_FILE
    done
    ;;
*)
    echo "unknown mode $mode" >&2
    exit 1
    ;;
esac
