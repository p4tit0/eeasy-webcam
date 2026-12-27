# Webcam

`crates/webcam` makes the camera a UVC webcam without the vendor application:
MJPEG at 1280x720, 1920x1080 and 2560x1440, at 25 or 15 frames per second.
Image controls go to the sensor, also while streaming (see
[control.md](control.md) to change them with `eeasy`): brightness, contrast,
saturation, hue, sharpness, power line frequency and white balance (automatic or
2800 to 6500 K, an approximation). Backlight compensation is listed because the
kernel advertises it, but it only accepts off: the sensor's version blackens the
image. The picture can also be mirrored or flipped.

Settings are written to `/data/custom/settings.json` 3 s after the last change
and applied again on the next start. Removing the file restores the defaults.

The process that owns the USB video node starts a capture child
(`webcam capture WIDTH HEIGHT FPS`) for every stream, because the vendor
pipeline cannot be started twice in one process. A child that ran the detectors
takes about 10 s to exit, and the host gives up on a stream that is not running
after 5 s, so grey frames are sent meanwhile. A host that gives up anyway leaves
the video function refusing every later stream until the camera restarts. A
child with detectors is also kept between streams of the same mode.

## Starting on boot

It only works on a boot where the vendor application has not run, see
[boot-hook.md](boot-hook.md). Install `camera/start.sh`, `camera/gadget.sh` and
the `webcam` binary in `/data/custom`, then create `/data/custom/boot-once` and
reboot. The camera shows up on the host about 10 s later, and again on every
power cycle.

`start.sh` restarts the program if it exits. A boot counts as healthy once the
program is running and the host has configured the device for about 20 s. After
three boots in a row that never get there, the vendor application starts again,
so unplugging three times within a few seconds of power is the way back without
a serial console. A power supply without a host counts as unhealthy too.

## Serial shell

| Command | Effect |
| --- | --- |
| `: >/data/custom/dev; reboot` | next boot offers a RAM disk to upload files |
| `sh /tmp/gadget.sh disk` | switches to the RAM disk now |
| `sh /tmp/gadget.sh webcam /data/custom/webcam` | switches back |
| `rm /data/custom/boot-once; reboot` | returns to the vendor application |

Logs are in `/tmp/start.log` and `/tmp/program.log`.
