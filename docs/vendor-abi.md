# Vendor capture interface

Recovered from the camera libraries with `llvm-objdump -d --triple=thumbv7`.
ARM 32-bit, AAPCS with hard float. Addresses are file offsets in each library.

## Sequence

| # | Library | Signature | Evidence |
|---|---|---|---|
| 1 | `libcam_svc.so` | `int camera_load_conf(void)` | entry `0x2824` overwrites `r0`; reads `/data/camera.conf` |
| 2 | `libcam_svc.so` | `buf_pool_init(void)` | entry `0x9234`; app calls it after loading the configuration (`0x15c80`) |
| 3 | `libvideo.so` | `void *video_stream_create(void)` | `0x3310` allocates and returns the handle, null on failure |
| 4 | `libvideo.so` | `int video_stream_set_camera_source(void *stream, const char *device)` | `0x2348`; the name is matched with `strcmp` |
| 5 | `libvideo.so` | `int video_stream_set_src_para(void *stream, const struct src_para *para)` | `0x24b4` |
| 6 | `libvideo.so` | `int video_stream_set_rotate(void *stream, int rotation)` | 0, 1 or 3 in `libcampan_svc.so` `0x726e` |
| 7 | `libvideo.so` | `int video_stream_start_camera(void *stream)` | non-zero is an error |
| 8 | `libvideo.so` | `int video_stream_set_frame_cb(void *stream, const struct frame_cb *cb)` | `0x2fec` |
| 9 | `libvideo.so` | `video_stream_return_frame(void *frame)` | `libcampan_svc.so` `0x7396` |
| 10 | `libvideo.so` | `video_stream_stop_camera(void *stream)`, `video_stream_release(void *stream)` | `nv12_record_stop` in `libuvc.so` |

Steps 3 to 8 follow `nv12_record_start` (`libuvc.so` `0x326c`) and
`campan_svc_media::start` (`libcampan_svc.so` `0x7218`), which agree.

## Structures

```c
struct frame_cb {
    int type;                             /* 2 */
    void *context;
    int (*callback)(void *context, void *frame); /* return 0 */
};

struct src_para {        /* 48 bytes, zero means "keep the default" */
    uint32_t height;
    uint32_t width;
    uint32_t fps;
    float    fps_float;
    uint32_t unknown[8];
};
```

## Devices

The webcam stream of the original app uses `ippu-0-0-1-0-201001` at 2560x1440.
`/data/camera.conf` names a second device, `ippu-0-2-1-0-201001`, at 1888x1062.

## Frame structure

Confirmed on the camera; 32-bit words at these offsets:

| Offset | Content |
|---|---|
| `0x00` | 2 |
| `0x0c`, `0x10` | width, height |
| `0x1c` | number of planes (2, NV12) |
| `0x20`, `0x24` | physical address of luma and chroma |
| `0x2c`, `0x30` | virtual address of luma and chroma |
| `0x38`, `0x3c` | size of luma and chroma in bytes |

## Behaviour

- `update_sns_type` is not needed before the source starts.
- The sensor tops out at 25 frames per second.
- The source can be opened again in the same boot after a clean release.
- `buf_pool_deinit` is empty; `mdp_sys_deinit` releases the pools.
- Frames must be returned, or the pipeline runs out of buffers.
- Stopping the original app after the USB function was removed oopses the kernel
  and disconnects USB; capture keeps working.

## Encoder (`librecorder.so`)

Recovered from `mjpeg_record_start` in `libuvc.so`. The order is:
`video_stream_create`, `video_rec_creat`, `video_rec_set_video_stream`,
`video_stream_set_camera_source`, `video_stream_set_src_para`,
`video_rec_set_para`, `video_rec_set_stream_cb`, `video_rec_start` (which
starts the camera). To stop: `video_rec_stop`, `video_rec_release`,
`video_stream_release`.

```c
void *video_rec_creat(void);
int video_rec_set_video_stream(void *recorder, void *stream);
int video_rec_set_para(void *recorder, const uint32_t *parameters);
int video_rec_set_stream_cb(void *recorder, const struct stream_cb *cb);

struct stream_cb {
    void *context;
    int (*callback)(void *context, const struct packet *packet); /* return 0 */
};

struct packet {
    uint32_t unknown;
    const uint8_t *data;
    uint32_t size;
};
```

Recorder parameters, as 32-bit words by byte offset; zero keeps the default:

| Offset | Content |
|---|---|
| `0x00`, `0x04` | width, height |
| `0x08` | bit rate in bits per second |
| `0x14` | codec, 3 is MJPEG |
| `0x38` | output container, 2 for a raw stream |

Stopping the pipeline logs `Vbuf destory pool error`, and a second start in the same
process hangs. A new process works, so each stream uses its own.

## Image attributes (libisp.so)

`EI_MI_ISP_{Get,Set}{Effect,Awb,Ae}Attr(int device, void *attribute)`, device 0,
while a pipeline is running. Always read, change and write back.

| Structure | Offset | Field | Values |
| --- | --- | --- | --- |
| Effect | 0 | contrast, u8 | neutral 128 |
| Effect | 1 | saturation, u8 | neutral 128 |
| Effect | 2 | brightness, i8 | neutral 0 |
| Effect | 3 | hue, i8 | neutral 0 |
| Effect | 4 | sharpness, i16 | neutral 0, about -1024 to 1023 |
| Awb | 0 | mode, i32 | 1 automatic, 0 manual, 2 to 5 presets |
| Awb | 4 | gains R, Gr, Gb, B, f32 | used in manual mode |
| Ae | 8 | power line, i32 | 0 off, 1 50 Hz, 2 60 Hz |
| Ae | 0x28 | backlight, i32 | 1 leaves the image black |

## Digital zoom (`libisp.so`)

`EI_MI_IPPU_GetChnCrop(0, channel, crop)` and `EI_MI_IPPU_SetChnCrop` take eight
words: enable, channel, left, top, width, height and the size of the channel,
which the driver fills in. Channel 0 is the video. Coordinates are in pixels of
the video, not of the sensor. A crop that leaves the frame stops the video.

## Overlays (`libvideo.so`)

`video_stream_rgn_open(stream, info)` returns a handle for
`video_stream_rgn_update(handle, info)` and `video_stream_rgn_close(handle)`.
`info` is twelve words: pixels, width, height, left, top, three unused, format,
layer, kind (2 for a bitmap) and show. The size is fixed when opening. Format
`0x10` is ARGB8888 with the alpha of each pixel, `0xff00a000` is ARGB1555 and
`0x0f` is 24-bit without alpha.

Only layer 0 shows on the video; it takes several regions, which may overlap.
A region shows only its first 1040 pixels or so of each row, so wider areas are
split into columns of 960.

## Detectors (`libcampan_svc.so`)

```c
void *campan_svc_init(void);                 /* context, null on failure */
void campan_set_det_cb(void (*cb)(const struct detections *));
void campan_svc_deinit(void *context);
```

`init` reads `/data/camera.conf` and `/data/campan_det.conf` and opens its own
video stream (`ippu-0-2-1-0`, 1888x1062), so the main pipeline must already be
running. It takes 1 to 3 s. `deinit` takes about 10 s; exiting without it
crashes and leaves the pipeline unusable until a reboot.

The callback runs about 5 times a second with four (pointer, count) pairs:

| List | Content | Entry size |
| --- | --- | --- |
| 0 | people | `0x4d8` |
| 1 | faces | `0x278` |
| 2 | heads | `0x2c` |
| 3 | hands | `0x28` |

Each entry starts with an identifier word followed by the box `x1, y1, x2, y2`
in the detector's 1888x1062 frame. Word 9 of a hand is its gesture: 1 for the
"OK" sign, 2 for an open palm, 3 for thumbs up, 4 for thumbs down and 9 for an
"L" of thumb and index; 0 for a fist, a "V", a pointing finger and the others.

## Motors (`/dev/ptz`)

A driver built into the kernel. It only counts steps: there are no end sensors.

| ioctl | Argument |
| --- | --- |
| `0x40045000`, `0x40045001` | pan and tilt limit, by value |
| `0x40045003` | run: pointer to `u32 {pan_dir, pan_steps, tilt_dir, tilt_steps}` |
| `0x80045004` | whether it is running |
| `0x5005` | stop |
| `0x80045006` | pointer to `u32 {pan, tilt}`, current counters |
| `0x40045007` | pointer to `u32 {pan, tilt}`, sets the counters |
| `0x40045008` | speed, by value |

Pan direction 0 turns right and increases the counter; tilt direction 3 moves up
and increases it, 2 moves down.
