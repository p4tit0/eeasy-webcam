# Boot hook

The system partition carries one change in `/etc/init.d/S70app_start`: when
`/data/custom/boot-once` exists, it is removed and `/data/custom/start.sh` runs
instead of the vendor application.

```sh
if [ -f /data/custom/boot-once ] && rm /data/custom/boot-once; then
    sync
    sh /data/custom/start.sh &
else
    auvc-campan &
fi
```

The marker is removed before the script runs, so a power cycle always brings the
vendor application back, whatever the script does.

The sensor works for another program only when the vendor application has not run
since power on. Booting through the hook gives that state.

## Installer

```
installer TARGET SOURCE LENGTH TARGET_SHA256 SOURCE_SHA256
```

Overwrites the start of the mounted root partition from RAM. It refuses unless
both hashes match, keeps every mapped file locked in memory, stops the other
processes, reads back what it wrote with direct I/O, restores the previous
content if the image does not verify, and reboots. The log is in
`/data/custom/install.log`.

Rehearse on an unused partition first. There is no known way to recover a camera
that no longer boots.
