# Control from the PC

The camera has a third USB interface (class `ff`, subclass `42`) next to the
video ones. The `eeasy` tool uses it:

```sh
cargo build --release -p eeasy
target/release/eeasy get
target/release/eeasy set brightness=10 mirror=on
target/release/eeasy restore
target/release/eeasy info
```

| Name | Values |
| --- | --- |
| `brightness` | -64 to 64 |
| `contrast` | 0 to 255 |
| `saturation` | 0 to 255 |
| `hue` | -90 to 90 |
| `sharpness` | 0 to 8 |
| `power-line` | 0 off, 1 50 Hz, 2 60 Hz |
| `white-balance` | 2800 to 6500, used when automatic is off |
| `white-balance-auto` | on or off |
| `mirror`, `flip` | on or off |
| `tracking` | off, person or face |
| `privacy` | on or off |
| `gestures` | on or off, off by default |
| `zoom` | 100 to 400, percent of the full view |
| `step` | 10 to 1000, motor steps of one tap of an arrow (up and down take half) |
| `text` | up to 64 characters |
| `show-text`, `show-clock` | on or off, off by default |

Values out of range are limited to the range. Changes apply while streaming and
are saved on the camera after 3 s, so unplugging it sooner loses them.

The same image controls are also available to any application through UVC.
Some systems cache UVC values and keep showing the old one after `eeasy set`.

## Zoom and captions

```sh
target/release/eeasy set zoom=200
target/release/eeasy set text="On air" show-text=on show-clock=on
```

The zoom is digital: the camera enlarges the middle of the picture, so it loses
detail. The text is drawn at the bottom left of the video, the date and time at
the bottom right. The camera has no clock: the computer gives it the time
whenever `eeasy` or the application connects, and the time is not shown after a
restart until then.

## Pan and tilt

```sh
target/release/eeasy move 300 0     # right
target/release/eeasy move 0 -100    # down
target/release/eeasy stop
target/release/eeasy centre     # face the front
target/release/eeasy save 1     # remember this position and zoom (1 to 8)
target/release/eeasy goto 1
```

Values are motor steps relative to the current position, positive to the right
and up, at most 9000 for pan and 900 for tilt per command. The motors have no
end sensors, so on every start the camera turns against its stops to find the
front, which clicks for a few seconds, and ignores movements for up to 20 s.
Afterwards movements are cut at 2300 steps to either side of the front, 550
down and 300 up.

## Tracking

```sh
target/release/eeasy set tracking=face
target/release/eeasy set tracking=off
```

The camera detects people or faces by itself and turns to keep the largest one
centred. It only does so while video is being captured. It stays within about
2000 pan and 400 tilt steps of where it pointed when tracking was turned on, and
a `move` or `stop` pauses it for 3 s.

Stopping the detectors takes about 10 s. If the resolution or frame rate changes
after tracking was used, the video is plain grey for that long.

## Remote control

| Key | Action |
| --- | --- |
| Arrows | tap: one step; hold: move until released |
| OK | face the front |
| AI | tracking: off, person, face |
| Power | privacy: black video |
| 1, 2 | go to a saved position; hold for 2 s to save it |
| Gear | mirror |
| Volume - and + | brightness |
| Magnifier - and + | zoom |
| Microphone | text and clock on or off |

The remote reaches positions 1 and 2; the others are for the computer.

The same privacy mode is `eeasy set privacy=on`.

The light cannot be turned off: it is blue while the computer receives the
picture and red otherwise, including in privacy mode.

## Gestures

After `eeasy set gestures=on`, while video is being captured, hold one of these
in view for about 2 s, and hide the hand before the next one:

| Gesture | Default action |
| --- | --- |
| "OK" sign | face tracking on or off |
| Thumbs up | privacy on or off |
| Open palm | none |
| Thumbs down | none |
| "L" of thumb and index | none |

The application chooses the action of each one: tracking, privacy, centre,
position 1 or 2, zoom in or out, text on or off, or nothing.

## Permissions

On Linux, if `eeasy` cannot open the camera:

```sh
sudo cp host/70-eeasy-webcam.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

and plug the camera in again. On Windows the camera asks for the WinUSB driver
by itself. Windows has not been tested yet.

## Protocol

A request is a vendor control transfer to the interface: request 1 (out) carries
a JSON `Request`, request 2 (in) returns the JSON `Response`, both at most
2048 bytes. Request 3 (out) carries a picture in parts of 4096 bytes, numbered
in the value field. The types are in `crates/protocol`.

On the camera the interface is a FunctionFS function without endpoints. The
program describes it before `gadget.sh` binds the gadget, which happens only
once: binding the video function a second time corrupts it in this kernel.
