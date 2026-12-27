# Webcam

`crates/webcam` makes the camera a UVC webcam without the vendor application:
MJPEG at 1280x720, 1920x1080 and 2560x1440, at 25 or 15 frames per second.
It has no image controls yet.

The process that owns the USB video node starts a capture child
(`webcam capture WIDTH HEIGHT FPS`) for every stream, because the vendor
pipeline cannot be started twice in one process.

## Running it

It only works on a boot where the vendor application has not run, see
[boot-hook.md](boot-hook.md). With `camera/start.sh` installed as the boot
script, USB comes up as a RAM disk holding uploads. Then, on the serial shell:

```sh
sh /tmp/gadget.sh webcam /data/custom/webcam
```

`camera/gadget.sh` and the `webcam` binary must be in `/data/custom`. The log is
in `/tmp/program.log`.
