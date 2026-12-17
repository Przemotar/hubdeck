# Linux sensors: checking on a real machine

The System monitor on Linux reads the kernel's sensor files (`app/src-tauri/src/engine/linuxhw.rs`).
The unit tests read a fake `/sys`; these steps check a real one.

## 1. What the machine gives

```bash
cargo test -p hubdeck linuxhw_live -- --ignored --nocapture
```

You should see a `hwmon:` line naming the chips (for example `k10temp [Tctl, Tccd1]`, `coretemp
[Package id 0, Core 0, ...]`, `amdgpu [edge, junction, mem]`), a `found:` line with the files picked,
and three `Reading { ... }` lines with values:

- `cpu_temp`: a number on any machine with an AMD (`k10temp`/`zenpower`), Intel (`coretemp`) or ARM
  board CPU, or an `x86_pkg_temp`/`acpitz` thermal zone. It should match `sensors` (lm-sensors) or
  the desktop's own monitor within a degree or two.
- AMD GPU: `gpu_load`, `gpu_temp` and `vram` all set. Run a game or `glxgears` and the load goes up.
- Intel GPU: `gpu_temp` only where the driver has a hwmon (Arc cards, `xe`); `gpu_load` stays None.
- NVIDIA with its own driver: these stay None here; HubDeck reads that card through NVML.

## 2. In the app

1. Put a **System monitor** key on the deck for each of: CPU temperature, GPU, GPU temperature,
   VRAM.
2. Each shows a value within a second or two, not a dash, where step 1 found one.
3. The log (`hubdeck cli doctor` says where it is) has a `hwmon sensors:` line and a
   `Linux sensors: CPU temperature ...; GPU ...` line.
4. Laptop with an AMD discrete GPU: when the card sleeps, the GPU key shows 0 % and the temperature
   a dash; the card should stay asleep (`cat /sys/class/drm/card*/device/power/runtime_status`
   keeps saying `suspended`).
5. Suspend and resume the computer: the keys keep their values.
6. Set a System monitor key's press to "Opens Task Manager / Activity Monitor / system monitor" and
   press it: the desktop's own monitor opens (KDE: System Monitor, `plasma-systemmonitor`; GNOME:
   `gnome-system-monitor`). If none is installed the key shows "no system monitor is installed"
   with the programs it looked for. `echo $XDG_CURRENT_DESKTOP` says which desktop HubDeck sees.

## If a value is missing

Send the output of these:

```bash
grep . /sys/class/hwmon/hwmon*/name /sys/class/hwmon/hwmon*/temp*_label 2>/dev/null
```

```bash
grep . /sys/class/thermal/thermal_zone*/type 2>/dev/null
```

```bash
ls /sys/class/drm/card*/device/ | grep -E 'gpu_busy|mem_info_vram|hwmon'
```
