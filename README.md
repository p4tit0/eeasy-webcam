# eeasy-webcam

[Português (Brasil)](README.pt-BR.md)

A replacement program for a generic "4K AI Webcam" with pan and tilt motors
(USB `1d6b:0102`, board `SV823-CC2008-V1.0`, Eeasy SV823 SoC, GC4663 sensor),
and PC applications to control it over USB, written in Rust.

It was developed and tested on a single unit. Other cameras sold under the same
name may have different hardware.

## What it does

- UVC webcam: MJPEG at 1280x720, 1920x1080 and 2560x1440, 25 or 15 fps. The
  sensor has 4 megapixels, so there is no real 4K.
- Image settings, presets, mirror and flip, saved on the camera.
- Person and face tracking with the motors.
- Pan and tilt from the PC or the remote, with two saved positions, and up to
  eight named ones, with zoom, from the PC.
- Privacy mode (black video), shown by the light.
- Five hand gestures with a chosen action each, off by default.
- Digital zoom, up to 4 times.
- A line of text, the date and time and up to 3 pictures over the video.

The microphone is not supported.

## Download

The [latest release](https://github.com/p4tit0/eeasy-webcam/releases/latest) has
the application for Linux and Windows, which keeps itself updated.

## Use

| Document | Content |
| --- | --- |
| [docs/app.md](docs/app.md) | the window application, Linux and Windows |
| [docs/control.md](docs/control.md) | the command line tool, remote, gestures, protocol |
| [docs/webcam.md](docs/webcam.md) | how the camera side works and starts |

```sh
cargo run --release -p eeasy-app     # window
cargo run --release -p eeasy -- get  # command line
```

The PC programs need Rust 1.95 or newer.

## Installing on a camera

**This changes the system partition of the camera. There is no known way to
recover a camera that no longer boots.** You need a serial console on the board
(UART at 115200 baud) and a verified backup of the whole flash before anything
else.

1. Build the programs for the camera with `scripts/build-camera.sh` (Docker).
2. Build the system image with the boot hook from your own backup, with
   `scripts/build-rootfs.sh`, and flash it with `crates/installer`, see
   [docs/boot-hook.md](docs/boot-hook.md).
3. Copy `camera/start.sh`, `camera/gadget.sh` and the `webcam` binary to
   `/data/custom`, create `/data/custom/boot-once` and reboot.

The camera keeps the vendor application, which takes over again after three
failed starts. The vendor libraries it already has are used at run time; none
are included here.

## Layout

| Path | Content |
| --- | --- |
| `crates/webcam` | the program on the camera |
| `crates/vendor` | bindings to the camera's libraries, see [docs/vendor-abi.md](docs/vendor-abi.md) |
| `crates/uvc`, `crates/protocol` | USB video requests and the control messages |
| `crates/eeasy`, `crates/app` | PC command line tool and window |
| `crates/installer`, `crates/probe` | flashing and hardware exploration tools |

## License

[MIT](LICENSE).
