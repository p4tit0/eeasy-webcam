# Taking over USB from the original application

Verified on the camera, in RAM only. A power cycle restores the original state.

## Why it is needed

When `auvc-campan` exits, the kernel leaves the USB gadget deactivated. Binding
the same or a new gadget to the controller then does nothing: the state stays
`powered` and the PC sees no device. Reloading the controller driver creates a
new gadget structure and clears the flag.

## Sequence

Start from a fresh boot, with USB still in its original configuration.

```sh
killall -9 auvc-campan; sleep 3
echo >/sys/kernel/config/usb_gadget/g1/UDC
cd /sys/bus/platform/drivers/lb_hdc
echo lb_hdc.0 >unbind; sleep 1; echo lb_hdc.0 >bind
```

Then create a new gadget (`g2`) with new function instances and write
`lb_hdc.0` to its `UDC` file. Device nodes for new video devices must be
created by hand from `/sys/class/video4linux/*/dev`.

The UVC function can be built with `create_uvc` from
`/etc/init.d/S65uvc-gadget`: source it with no arguments, then point
`GADGET_GROUP_DIR` at `g2`. Set the device class to `EF/02/01`.

## After the takeover

`camera/gadget.sh webcam PROGRAM` turns `g2` into an MJPEG webcam and runs
`PROGRAM` with `UVC_DEVICE` set to the new node. `camera/gadget.sh disk` stops
it and turns `g2` into a RAM disk to upload the next build, with no reboot.

Never reload the controller driver while a gadget still has a `UDC` value: the
driver binds it again on load, fails and leaves no controller.

The gadget only connects to the PC once a program opens the video node.

## Rules

- Kill the application while the video function is still bound. Killing it
  after the function was removed oopses the kernel.
- Do not rebind the controller driver after such an oops: the kernel panics in
  `composite_setup` on the next enumeration.
- Do not reuse the functions of `g1`.

## Verified result

A mass storage function and a UVC function created in `g2` both enumerate on
the PC, and the UVC function node receives the connect and setup events.
