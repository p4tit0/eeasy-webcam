#!/bin/sh
# Installed as /data/custom/start.sh, see docs/boot-hook.md.
# Makes the camera our webcam, or a RAM disk for uploads when "dev" exists.
unset LD_PRELOAD
exec >/tmp/start.log 2>&1
set -x
HOME_DIR=/data/custom
UDC_STATE=/sys/class/udc/lb_hdc.0/state
PID_FILE=/tmp/gadget.pid

arm() {
    : >$HOME_DIR/boot-once
    sync
}

connected() {
    case $(cat $UDC_STATE) in
    configured | suspended) return 0 ;;
    esac
    return 1
}

healthy() {
    echo 0 >$HOME_DIR/attempts
    arm
}

webcam() {
    sh /tmp/gadget.sh webcam $HOME_DIR/webcam
}

# Armed up front, so that unplugging early does not lose the webcam. Three boots
# in a row that never become healthy leave the vendor application in charge.
attempts=$(($(cat $HOME_DIR/attempts 2>/dev/null || echo 0) + 1))
echo $attempts >$HOME_DIR/attempts
sync
[ $attempts -lt 3 ] && arm

echo >/sys/kernel/config/usb_gadget/g1/UDC
dd if=/dev/zero of=/tmp/x.img bs=1M count=4
cp $HOME_DIR/gadget.sh /tmp/

if [ -f $HOME_DIR/dev ] && rm $HOME_DIR/dev; then
    sh /tmp/gadget.sh disk
    sleep 10
    connected && healthy
    exit 0
fi

webcam
ticks=0
restarts=0
done=
set +x
# The PID file goes away when gadget.sh switches modes.
while sleep 5 && [ -f $PID_FILE ]; do
    if ! kill -0 "$(cat $PID_FILE)" 2>/dev/null; then
        [ $restarts -lt 5 ] || break
        restarts=$((restarts + 1))
        ticks=0
        echo "webcam exited, restart $restarts"
        webcam
        continue
    fi
    ticks=$((ticks + 1))
    if [ -z "$done" ] && [ $ticks -ge 4 ] && connected; then
        healthy
        done=1
        echo healthy
    fi
done
