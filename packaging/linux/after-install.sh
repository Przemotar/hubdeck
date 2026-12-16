#!/bin/sh
# after the .deb or .rpm is installed: the udev rule it brought (70-masterhub.rules) takes effect for the
# deck already plugged in, without a restart; never fails the installation (a container has no udev)
if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload || true
    udevadm trigger --subsystem-match=usb --attr-match=idVendor=2516 --action=change || true
    udevadm trigger --subsystem-match=misc --sysname-match=uinput --action=change || true
fi
exit 0
