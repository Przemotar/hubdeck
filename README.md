<p align="center">
  <img src="site/images/icon.png" width="96" height="96" alt="HubDeck">
</p>

<h1 align="center">HubDeck</h1>

<p align="center">
  <b>A free, open-source alternative to the official software for the Cooler Master MasterHUB modular deck.</b><br>
  A deck that helps without being asked, moving scenes behind your keys, profiles that follow your apps, Stream Deck plugins.<br>
  Windows and macOS, Linux experimental. No account, no cloud, no telemetry unless you turn it on.
</p>

<p align="center">
  <a href="https://github.com/Przemotar/hubdeck/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Przemotar/hubdeck?label=release&color=6e56ff"></a>
  <a href="https://github.com/Przemotar/hubdeck/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Przemotar/hubdeck/ci.yml?branch=main&label=CI"></a>
  <a href="https://przemotar.github.io/hubdeck/discord"><img alt="Discord" src="https://img.shields.io/badge/Discord-join-5865F2?logo=discord&logoColor=white"></a>
  <a href="#license"><img alt="License: MIT or Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue"></a>
  <img alt="Windows, macOS, Linux (experimental)" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux%20(exp.)-555">
</p>

<p align="center">
  <a href="https://github.com/Przemotar/hubdeck/releases/latest/download/HubDeck-windows-x64-setup.exe"><b>Download for Windows</b></a> ·
  <a href="https://github.com/Przemotar/hubdeck/releases/latest/download/HubDeck-macos.dmg"><b>Download for macOS</b></a> ·
  <a href="#install">Linux (.deb, .rpm)</a> ·
  <a href="https://przemotar.github.io/hubdeck/">Website</a> ·
  <a href="#faq">FAQ</a>
</p>

<p align="center">
  <a href="https://przemotar.github.io/hubdeck/"><img src="docs/images/hubdeck-1.0.webp" width="860" alt="The deck by itself: a call starts and the dial becomes a mute button, one press pastes a screenshot, a free knob takes the volume of the music, open windows on the keys, a sentence that changes the look, and four moving scenes"></a>
</p>

**Safe to try:** HubDeck never writes firmware, and you do not uninstall anything. To go back, quit
HubDeck and start the official app; your modules are unchanged.

> HubDeck is an independent project. It is not made, endorsed or supported by Cooler Master.
> "Cooler Master" and "MasterHUB" are trademarks of their owner and are used here only to say
> which hardware this software works with.

## Quick start

1. [Download for Windows](https://github.com/Przemotar/hubdeck/releases/latest/download/HubDeck-windows-x64-setup.exe) or [for macOS](https://github.com/Przemotar/hubdeck/releases/latest/download/HubDeck-macos.dmg) and install it. The app is not code-signed yet, so the first start needs one extra click ([step by step](#install)).
2. Quit the official MasterHUB app: two apps cannot drive the deck at once.
3. Open HubDeck from the tray and click **Yes, make my deck**. It is made at once from the programs you use. Then touch up to
   five things and say what stays, or leave it as it is. No account and no AI needed.

## Supported modules

| Module | Windows 10/11 | macOS 12+ | Linux (experimental) |
|---|---|---|---|
| Base with the edge light | ✓ | ✓ | ✓ |
| 15 LCD keys | ✓ | ✓ | ✓ |
| Dial with its round screen | ✓ | ✓ | ✓ |
| 3 knobs | ✓ | ✓ | ✓ |
| 5 faders | ✓ | ✓ | ✓ |
| 2 rollers | ✓ | ✓ | ✓ |

Checked module by module on real hardware (Linux on Fedora 44 / KDE Wayland). Attach and take off
modules while HubDeck runs; it finds where each one sits and how it is turned. Up to eight bases
at once, each with its own lights, profiles and scene (tried here with one real base and simulated ones).

## Highlights

![HubDeck: the deck drawn live with an aurora behind the keys and on the dial, and beside it "What would you like to change?"](docs/images/hubdeck-main.png)

- **The deck helps without being asked.** A call starts, and the dial becomes your mute button. You take a screenshot, and one
  press pastes it. A program starts to play, and a free knob becomes its volume. Each of these can be switched off.
- **One place to change it, right next to the deck.** *Change something* has looks, ready-made keys and decks for your programs.
  You try every change on the real deck first, then keep it, see another version or undo it. With your own
  [Claude Code](https://claude.com/claude-code) you can also say it: "darker and fewer keys".
- **Your screen and windows on the keys.** A piece of the screen, live, on a key (Windows). Every open window one press away.
- **Every module, live.** 15 LCD keys, the round dial, knobs, faders, rollers and the edge light,
  found and drawn as they sit on your base, while it runs.
- **Profiles that follow the app in front**, with per-app volume, mute, media with cover art, OBS,
  Home Assistant, monitor brightness and system stats.
- **Stream Deck plugins** run in HubDeck: *Services, plugins* lists about 300 that install with one
  click (the open ones on Elgato Marketplace, the OpenAction catalog and GitHub), with filters and
  search; also the plugins your Stream Deck app already has, and any `.streamDeckPlugin` you open
  with HubDeck or drop on its window. Of 53 popular ones checked, 44 start and draw on Windows
  (marked "tried in HubDeck"; [the list](docs/STREAMDECK-PLUGINS.md#tried)); tell us when one does
  not work.
- **A living deck.** The 15 keys show one moving scene behind your icons, as if they were windows onto it, and it answers your
  presses. Most have a picture of their own on the dial, too. 20 of them, the seasonal ones first in their season: from a gingerbread village to a lava lamp
  ([below](#the-living-deck)).
- **Safe by design.** Firmware is never written; dangerous commands are refused in code. Nothing
  leaves your computer unless you turn it on ([PRIVACY.md](PRIVACY.md)).
- **Updates you control.** Nothing installs until you click Install, with the changes shown first;
  **Go back to the version before** in Settings; daily profile backups with Restore.
- **Light.** About 3 % of one CPU core in the tray with a clock and meters on the keys, 13 % with 18
  animations on the deck, 18 % with a scene moving on the keys and the dial. About 350 MB of memory,
  most of it what the graphics card's driver takes for the scenes (Windows, measured for 1.0.0).
- **Your language and your fonts.** English, Polish and Japanese built in, or a language file of
  your own; any font on your computer for the text on the deck.

## Built from what deck owners complain about

Before and while building HubDeck we read what owners of the MasterHUB and of other decks (Stream
Deck, Loupedeck, Logitech MX Creative Console, Razer Stream Controller) say goes wrong: reviews,
vendor forums, GitHub issues and about 1,200 Reddit posts of 2025-2026. The ones that shaped HubDeck
most, with their sources:

| What owners say | What HubDeck does |
|---|---|
| "Nearly every update ... breaks almost everything"; people roll back by hand ([r/elgato](https://redd.it/1tg0k8o), [r/elgato](https://redd.it/1vhfyp9)) | Nothing installs until you click Install, with the changes shown first; **Go back to the version before** in Settings, signed like any update, your profiles backed up first |
| A press does nothing, or arrives seconds later, and you cannot tell which ([r/elgato](https://redd.it/1tin7ed)) | Every press **frames the key at once**; an action that failed leaves a **red corner** and the window says why |
| Official integrations broken for weeks: OBS, weather, Spotify ([r/elgato](https://redd.it/1tu968o), [r/elgato](https://redd.it/1u7j0sq)) | OBS, Streamlabs, now playing, weather and Home Assistant are **built in**; Stream Deck plugins run beside them, restarted when they crash, stoppable by hand |
| Forced accounts, a store, an ad in paid software ([r/elgato](https://redd.it/1vei16t), [r/elgato](https://redd.it/1ueyj99)) | **No account, no store, no ads, no telemetry unless you turn it on.** Open source |
| The vendor walks away and the hardware becomes a brick ([r/Loupedeck](https://redd.it/1ux25ju), the MasterHUB itself) | MIT or Apache-2.0, the protocol documented in [PROTOCOL.md](PROTOCOL.md): anyone can keep it going |
| "What do I use it for if I don't stream?" (the most discussed non-hardware thread, [r/elgato](https://redd.it/1wh69jh)) | The first deck is made at once from the programs you use, and ***What else can it do?*** shows what fits you next |
| Companion apps that take 2-4 GB of memory ([Logitech reviews](https://www.target.com/p/logitech-mx-creative-console-9-customizable-buttons-with-lcd-screens-graphite/-/A-1006718799)) | Measured before every release: about 13 % of one CPU core and 350 MB with 18 animations on the deck, memory flat over 5 minutes (Windows, 1.0.0) |
| "Commands did not save properly", a setup lost ([APH Networks](https://aphnetworks.com/reviews/cooler-master-masterhub/2)) | Every change saved at once and written safely; daily backups with Restore |

## Install

Download from [Releases](https://github.com/Przemotar/hubdeck/releases).

**Windows 10 and 11**: run `HubDeck_x.y.z_x64-setup.exe`. Windows SmartScreen may say it does not
know the app (it is not signed with a paid certificate): choose *More info > Run anyway*.

**macOS 12 or later** (Apple silicon and Intel): open the `.dmg` and drag HubDeck to Applications, or with
Homebrew: `brew install --cask przemotar/tap/hubdeck`.
The app is not notarised by Apple yet, so the first time macOS says it "could not verify" HubDeck.
Once only:

1. Click *Done* (not *Move to Trash*).
2. Open System Settings > Privacy & Security, scroll to Security and click *Open Anyway* next to
   the line about HubDeck; confirm with your password or Touch ID.
3. Click *Open* in the next message.

On macOS 14 and older, right-click HubDeck in Applications and choose *Open* also works. To send
shortcuts, scroll and type text from the deck, allow HubDeck in Privacy & Security > Accessibility; the
app asks for it with a button. Since macOS 27.3 it is not on that list by itself: press *+* under the
list, choose HubDeck in Applications and turn it on. Setting one app's own volume (macOS 14.2 or later) asks once for
System Audio Recording: HubDeck plays that app's sound at the level you set and records nothing.
**Linux** (x86-64, experimental): [.deb](https://github.com/Przemotar/hubdeck/releases/latest/download/HubDeck-linux-x64.deb) for Ubuntu 22.04, Debian 12 and newer,
[.rpm](https://github.com/Przemotar/hubdeck/releases/latest/download/HubDeck-linux-x64.rpm) for Fedora:

```sh
sudo apt install ./HubDeck-linux-x64.deb    # Ubuntu, Debian
sudo dnf install ./HubDeck-linux-x64.rpm    # Fedora
```

The package brings the udev rule that lets you use the deck, and HubDeck updates itself through `apt` or `dnf` when you
click *Install and restart*. To take it off: `sudo apt remove hub-deck` or `sudo dnf remove hub-deck`.

Anywhere else, build it from the source (below) and let your user open the deck's USB ids yourself. A copy built from the
source does not update itself.

```sh
sudo install -m 644 packaging/linux/70-masterhub.rules /etc/udev/rules.d/
sudo rm -f /etc/udev/rules.d/99-masterhub.rules   # the old name, which granted nothing (#17)
sudo udevadm control --reload && sudo udevadm trigger
```

On NVIDIA under Wayland a WebKitGTK window can open empty or black. HubDeck now starts with
`WEBKIT_DISABLE_DMABUF_RENDERER=1` there by itself, which mended it for a user on Nobara (2026-11).

The whole deck works: keys, dial, knobs, faders, rollers and the base's light. So do system and
per-app volume, microphone mute, media keys and now-playing with cover art (MPRIS), the installed
apps and their icons, idle and lock detection, and typing, hotkeys and scrolling through a virtual
keyboard. Passwords are kept in the Secret Service or KWallet, lights follow the music, and KDE Plasma's
monitor brightness works; other desktops' does not yet. `hubdeck cli doctor` checks
these pieces on the machine and prints what works (run it with HubDeck closed: it takes the modules
from the app for a moment).

Close the official MasterHUB app first: two apps cannot drive the deck at once.

### Platforms

| System | Every release | On a real deck |
|---|---|---|
| Windows 10 and 11 | built and tested by CI | checked before every release (modules, window, a soak of memory and CPU) |
| macOS 12 or later | built, signed and tested by CI | checked every few weeks; last: 2026-12-24, 1.0.0 before its release |
| Linux (experimental) | built and tested by CI; the packages are installed, started and updated on clean Ubuntu, Debian and Fedora | checked on a real deck: every module, keys and dial drawn, LEDs, volume, media, apps and icons, virtual keyboard (`hubdeck cli doctor`) (2026-11-09) |

Something wrong on a Mac? Please [open an issue](https://github.com/Przemotar/hubdeck/issues): Mac
reports are checked on a deck first.

### Known issues

- The window shows the dial's animations at about 8 frames a second; the dial itself plays them
  at 15 or more.
- macOS: after HubDeck restarts, the keys or the dial sometimes stop taking pictures; HubDeck tries
  to restart that module by itself, and taking it off the base and putting it back always helps.
- macOS 12 to 14.1: one app's own volume cannot be set (the system and the player can).
- Elgato Marketplace plugins with copy protection do not run, also when the Stream Deck app has
  them (Elgato keeps their files encrypted on disk); the catalog says which ones come only through
  Elgato's app. Plugins from their authors' own pages run.
- Elgato, Hue and Govee lamps, Twitch, and clips in NVIDIA, Medal and Game Bar were tried against stand-ins so far, not the real
  thing. The battery of ordinary Bluetooth headphones does not show: Windows has no documented way to ask for it.
- Twitch asks for a free app of your own on its site; HubDeck leads you through it step by step (about
  three minutes, once).
- Linux: monitor brightness works on KDE Plasma
  only; the udev rule above must be installed for the deck and for typing, hotkeys and scrolling.
- A module that drops off USB when you press it (Windows plays its unplug sound, the keys go blank
  for a moment) has a loose contact with the base: take it off and put it back firmly.

## What it does

<details>
<summary><b>Everything in detail</b> (modules, profiles, actions, plugins, the first minutes, what it does by itself, integrations, lights, looks, ready-made profiles, safety)</summary>

Coming next: a shared profiles gallery.

**Deck and modules**
- Every module: 15 keys, dial with its 240x240 screen, knobs, faders, rollers and the base. Attach and
  remove modules while it runs; HubDeck finds where each one sits and how it is turned.
- The window draws your deck as it is on the desk, live: the very pictures the keys and the dial
  get (clocks, values, covers), LED colors and the edge light. Press, turn or slide anything to
  select it.
- Several hubs (bases): small above the deck in the window, each turned as it stands. Every one has its own name, lights, profiles,
  pages, scene and screensaver, or the first one's.
- Modules you own but have not attached stay on a shelf beside the deck, still editable.

**Profiles that follow you**
- Your home profile is the one you pick. An app with its own profile takes over while it is in
  front (even one window: `chrome.exe: YouTube` on Windows, `Google Chrome: YouTube` on macOS) and
  gives back when you leave it; the *Auto-switch* switch in the top bar stops
  switching. Switching is drawn in tens of milliseconds.
- Key pages, press / hold / double press on every key, knob and the dial, multi-actions with delays
  and conditions, a keyboard macro recorder, toggles, several modes on one dial.
- Profiles in a OneDrive or Dropbox folder to share them between PCs; daily backups with
  one-click restore; import of profiles exported by the official app (`.mhz`, beta).

**Actions**
- Save a clip in NVIDIA, Medal, Game Bar or OBS, with *saved* on the key only when the file is there; a counter whose number OBS can
  read; a window put in its place (Windows); your webcam's zoom, brightness, focus and warmth on knobs (Windows).
- Open apps, files and websites (with the app's own icon), run commands, hotkeys (F13-F24, media
  keys, and a mode that games can read), type text, scroll.
- System, per-app, "app in front" and microphone volume (per app on macOS 14.2 or later); microphone mute for every app; switch the
  speakers or microphone; play sounds (a small soundboard).
- Multimedia (play, pause, tracks), now playing with cover art, seek in 12 players; monitor brightness (DDC/CI),
  and on Windows the monitor's input and volume;
  system monitor (CPU, memory, GPU, temperatures, on macOS too; network and disk traffic); the battery of a mouse or a wireless pad; clock and timer; deck brightness.
- On the dial for fun and focus: Mochi, a pet that gets hungry, sleepy and happy (with a picture of
  your own as its body if you like), Pomodoro and the weather; screensavers for the whole deck.

**Plugins made for Stream Deck**
- Install a `.streamDeckPlugin` (open it with HubDeck, drop it on the window, or pick it), use
  the plugins Elgato's Stream Deck app already installed, or pick one under *Services, plugins*: about
  300 from Elgato Marketplace's open ones, the OpenAction catalog and GitHub (Discord, Spotify,
  OBS, Home Assistant, Philips Hue, VS Code and more), with filters for the source, this computer,
  dial and knobs and what was tried in HubDeck. *Use it* after Install opens the deck with the
  plugin's actions first, and they join "What should it do?". 44 of 53 popular ones checked run on Windows
  ([the list](docs/STREAMDECK-PLUGINS.md#tried)). Keys are a 5x3
  keypad, the dial and knobs are dials, the plugin's own settings page shows in the panel on the right.
  Many plugins are written in JavaScript and need [Node.js](https://nodejs.org) 20 or later
  installed; HubDeck says so when one does. How it works and what to expect:
  [docs/STREAMDECK-PLUGINS.md](docs/STREAMDECK-PLUGINS.md).

**The first minutes, then "Change something"**
- *Yes, make my deck* (no AI needed): HubDeck makes a deck for your modules from the programs you use, then shows up to five
  things on the hardware; the one to touch blinks. Say what stays and pick what should be there instead.
- *Change something*, always beside the deck: a look, a ready key or a deck for a program goes on trial at once. *Keep*,
  *Another way* or *Undo*; the last changes are there to go back to.
- With your own Claude Code (a Claude Pro or Max plan, or an Anthropic API key) say in a sentence what you want, and it puts two
  or three ways of doing it on trial. Everything else works without it. More in [docs/ASSISTANT.md](docs/ASSISTANT.md).
- *What else can it do?* lists the things worth knowing, the ones that fit you first.

**What the deck does by itself**
- The dial shows what matters now: a call (press to mute), a screenshot (press to paste), a finished download, a timer, a new song.
- A free knob takes the volume of a program that starts to play and lights up in its colour. The key you usually press next
  lights up; it learns on your computer only.
- Hold a key and turn the dial: that program's volume, that lamp's brightness.

**Your screen and windows**
- On Windows: a piece of the screen on a key, live, also when its window is covered; desks that put some windows away and bring
  others; your screen on the keys, to press where a window should go; what you copied last.
- Open windows as live pictures (their names on a Mac), and *Someone is here*: one key silences the computer and hides your windows.
- Your own apps and scripts can show their state on the deck (an agent waiting, a build running)
  and offer actions: [docs/APP-CONTRACT.md](docs/APP-CONTRACT.md).

**Integrations**
- OBS Studio and Streamlabs Desktop: scenes, record, stream, replay, sources, mixer, with the live
  state on the keys, and the frames your OBS stream loses.
- Twitch through a free app of your own: chat, clips, ads, title, markers.
- Lamps on your network without Home Assistant: Elgato Key Light, Philips Hue, Govee.
- Spotify (like, playlists; with Spotify Premium, through a free developer app of your own), Home Assistant (devices, scenes, lights, services), MIDI to any DAW.
- Claude Code: a key per coding session that shows whether it works, needs your permission or
  waits for you. Only the state and the project folder name are sent; never your prompts.
- Plugins in any language over a local WebSocket, and a local API for scripts; see
  [docs/PLUGINS.md](docs/PLUGINS.md).

**Lights**
- One lighting style for the whole deck, or a color and effect per knob and fader and for the edge.
- Lights that mean something: a muted microphone, being on air, a session that needs you, a timer
  that ran out, levels as brightness.

**Key looks**
- Labels, colors, styles (flat, gradient, glass, outline), your own pictures and animated GIFs, one
  picture, a clock or a live graph across all 15 keys.
- A look editor in the key's Look panel (templates, background, icon, label, extras such as
  patterns, a badge and motion), and **Full editor** for the key on the whole window, several keys
  at once; save a key as a PNG or a page as a Stream Deck icon pack. A key can change its look while
  something holds (CPU over 80 %, music playing, the microphone muted, an app in front, a time of
  day) and show a value in its label.
- The living deck: scenes behind the icons across all 15 keys, answering presses
  ([more](#the-living-deck)).
- Lucide icons and 300 game icons (game-icons.net) with search; install icon packs, including
  Stream Deck icon packs.

**Ready-made profiles**
- Everyday desk, OBS streaming, Discord and meetings, Photoshop, Illustrator, Lightroom, video
  editing, Claude Code, a game action bar, and games on their default keys: Diablo IV, Baldur's
  Gate 3, Counter-Strike 2, Valorant, Fortnite, Minecraft, League of Legends
  ([how to set up a game](docs/GAMES-SETUP.md)). Each one adapts to the modules you have.

**Sharing**
- A profile and all its pictures as one `.hubdeck` file; secrets in web requests are left out.

**Safe and light**
- The module firmware is never updated or changed. Commands that could rewrite serial numbers,
  reset a module or flash firmware are not part of HubDeck's protocol code, and hand-built reports
  carrying them are refused.
- No account, no cloud, no telemetry unless you turn it on. HubDeck goes online only for the update check
  (on by default, Settings > Updates), album covers of what plays, and what you turn on. After a few days it
  asks once whether it may send a daily report of what is used and what breaks, and shows you that very
  report first; the full list is in [PRIVACY.md](PRIVACY.md).
- About 3 % of one CPU core and 330 MB of memory while it waits in the tray (measured on the
  release build with the deck attached, a clock and meters on the keys); the window exists only
  while it is open.
- If HubDeck ever stops unexpectedly, a small guard hands the deck back to its firmware and starts
  HubDeck again; the window then says when it happened, and *Report this crash* opens a bug
  report with the details filled in (nothing is sent until you send it).
- Tray app that starts with the system; dark and light look; English, Polish and Japanese.

</details>

## The living deck

![The Look page: the Gingerbread Village behind the keys and on the dial, and the list of scenes on the right](docs/images/hubdeck-living-deck.png)

**[Try the 20 scenes on a drawn deck](https://przemotar.github.io/hubdeck/#living-deck)**, or see how the
**[Gingerbread Village](https://przemotar.github.io/hubdeck/village/)** is made of nothing but code.

The keys module can be one picture instead of fifteen squares. A scene is drawn live behind your
icons and seen through the key windows, moving all the time, and a press does something in it:
leaves thrown out of the key, a gust through the cherry blossom, koi swimming to the key for food,
a jump to hyperspace. Your icons and labels stay on top, with a soft dark halo behind them so they
stay readable.

Open **Look > Living deck** in the window. A click puts a scene on your deck at once, with its colors on the edge light, and
**Undo** takes it back. The scenes:

- **Teardown**: the deck with its lid off, large parts under a swaying lamp; a press makes the part answer
- **Clockwork**: a brass watch movement at the edges of the keys, its balance wheel on the dial; a press winds the train
- **Aquarium**, **Fireplace**, **Lava Lamp** and **Summer Night**: a reef in late light, a hearth with a kettle and a cat, the
  inside of a lamp from very near, a meadow with fireflies
- Christmas: **Gingerbread Village** (gingerbread people skating in a village baked for Christmas, while somebody slowly eats
  the cookie moon) and **First Star Window** (Christmas Eve from inside a warm cottage; snow settles on your icons and a press
  knocks it off)
- New Year: **Midnight over the River** (fireworks over an old town; a press sends up a rocket of your own)
- Winter: **Aurora over the Spruces** and **Frost Pane** (a press melts the frost on its key)
- Halloween: **Hollow Hill** (a crooked manor on a knoll, a harvest moon, a graveyard in the fog)
- **Fuji and sakura**, **Koi pond** and **Tokyo Rain**: a lake under Mount Fuji, a pond seen from above, a street at night
  through wet glass
- **Code rain**, **Synthwave**, **Cyber rig**, **Nebula** and **Spectrum**; the last one shows what plays on your speakers (on a
  Mac from macOS 14.2; HubDeck listens only while it is on and records nothing)

Seasonal scenes come first in their season, each with its season's mark; outside their dates
(Halloween Oct 1 - Nov 5, Christmas Dec 1 - Jan 6, New Year Dec 27 - Jan 2, winter Dec 1 - Feb 29)
they wait in a closed row, still there to pick.

**Save as mine** keeps a look of your own.

The scenes are drawn by the graphics card, up to 24 frames a second (as many as the key screens
show). On a computer without a graphics card HubDeck can use, the window says so and the deck runs
without them.

**Screensaver**: after the minutes you set without a touch, the scene you have, another one or a picture of your own fills all 15
keys, and the dial can show a clock. The first touch only ends it, it does not press a key.

## Screenshots

**What else can it do?** The things worth knowing, the ones that fit you first; each has a switch or a key to try.

![The panel "What else can it do?" beside the deck](docs/images/hubdeck-can.png)

**Plugins**: about 300 Stream Deck plugins one click away under Services, plugins, and the ones your
Stream Deck app has; each shows its CPU and memory, and you can stop and start it by hand.

![Services, plugins: about 300 plugins, a search and the "Tried in HubDeck" filter](docs/images/hubdeck-plugins.gif)

## FAQ

**Can HubDeck damage or brick my modules?**
No. HubDeck never writes firmware. Commands that could rewrite serial numbers, reset a module or
flash firmware are not part of its protocol code, and reports carrying them are refused
(`crates/mh-protocol/src/safety.rs`).

**Do I need to uninstall the official app? Can I go back?**
No uninstall is needed; just quit the official app first, since two apps cannot drive the deck at
once. To go back, quit HubDeck (tray > Quit) and start the official app; your modules are unchanged.

**Does it work with a Stream Deck or other decks?**
No, it drives the MasterHUB only. It runs plugins *made for* Stream Deck on the MasterHUB.

**Is the AI required? Does it cost anything?**
No. The first deck, the editor and everything else work without it. The optional assistant runs on your
own Claude Code, which needs a Claude Pro or Max plan or an Anthropic API key.

**Why is the app unsigned? Is it safe?**
Code-signing certificates cost money every year; the installers are built from this repository by
GitHub Actions, and each release lists the files' SHA-256. The source is all here, and
[PRIVACY.md](PRIVACY.md) lists everything that can go online.

**Linux?**
Experimental, and checked on a real deck (Fedora 44 / KDE Wayland). There is a .deb and an .rpm
([Install](#install)); the deck and its system integrations (volume,
media, apps, idle/lock, typing) work; monitor brightness on KDE Plasma only. `hubdeck cli doctor` reports what
the machine supports. The System monitor reads the kernel's sensors: CPU temperature, AMD GPU load,
temperature and memory, and Intel GPU temperature where the driver gives one (not Intel's load).

## Documentation

- [Stream Deck plugins](docs/STREAMDECK-PLUGINS.md): what runs and how
- [The deck assistant](docs/ASSISTANT.md) and [your own apps on the deck](docs/APP-CONTRACT.md)
- [Games](docs/GAMES-SETUP.md), [sharing profiles](docs/SHARING.md), [the command line](docs/CLI.md)
- [Plugins for developers](docs/PLUGINS.md), [MCP tools](docs/MCP.md)
- [The USB protocol](PROTOCOL.md), [architecture](ARCHITECTURE.md), [how it was built](docs/CASE-STUDY.md)
- [Comparison with the official app](docs/OFFICIAL-APP.md)

## Background

The MasterHUB is good hardware: a base with an edge light, and modules you arrange as you like (15
LCD keys, a dial with a round screen, knobs, faders, rollers). Its official software has not kept up:
pieces promised to backers (an SDK, macOS support, more integrations) have not arrived, updates are
rare, and owners ask about bugs and whether it will stay supported
([what we found](docs/OFFICIAL-APP.md)). HubDeck is a new, open app for the same hardware, so the
deck keeps working and keeps getting better. The protocol was worked out from public research and checked
module by module on real hardware; see [PROTOCOL.md](PROTOCOL.md).

## Build from source

You need Rust (1.90 or later), Node 22 or later with pnpm, and on Windows the Visual Studio C++
build tools (the "Desktop development with C++" workload); on macOS the Xcode command line tools
(`xcode-select --install`); on Linux the WebKitGTK 4.1, GTK 3, libsoup 3, libusb 1.0 and ALSA
development packages (Fedora: `webkit2gtk4.1-devel gtk3-devel libsoup3-devel libusb1-devel
alsa-lib-devel libappindicator-gtk3-devel`).

```
cd app
pnpm install
pnpm tauri dev      # run with hot reload
pnpm tauri build    # installers in target/release/bundle/
```

Tests: `cargo test -p mh-protocol -p mh-device -p hubdeck` and `pnpm test` in `app/`. Without the
hardware, `pnpm dev` and http://localhost:1420/?demo show the window with a sample deck.

How it is built:

- `crates/mh-protocol`: the HID protocol of the modules (encode and decode, no I/O), as verified on
  hardware in [PROTOCOL.md](PROTOCOL.md).
- `crates/mh-device`: USB HID transport and the hot-plug hub.
- `app/`: the Tauri 2 app, the engine in Rust (`app/src-tauri/src/engine/`) and the window in React.

More in [ARCHITECTURE.md](ARCHITECTURE.md).

## Community

HubDeck has a [Discord server](https://przemotar.github.io/hubdeck/discord): rate the living deck's
presets, post ideas and vote on them (each week the three with the most votes become GitHub issues),
ask how to set something up, show your deck. Bugs still go to GitHub issues, where they are tracked
until they are fixed. The server's bot reads messages so the maker gets summaries, made with the
help of AI; it does not chat or answer by itself.

## Feedback and contributing

- Something does not work: **Feedback > Report a problem** in HubDeck's top bar opens
  [the form](https://github.com/Przemotar/hubdeck/issues/new?template=bug.yml) with your version,
  system, modules and the last errors filled in (addresses, keys and paths left out); you see it
  all before sending. After a crash, the window offers **Report this crash** the same way. No
  GitHub account: **Feedback > Report on Discord** copies the same and opens the Discord's #help.
- A module acting up (a light stuck on one colour, a key or fader that does nothing):
  **Settings > Diagnostics** tests its lights or screen and controls, shows what it reports and
  whether it dropped off, and copies a report without serial numbers.
- An idea: [suggest a feature](https://github.com/Przemotar/hubdeck/issues/new?template=feature.yml).
- Questions, setups, profiles: [Discussions](https://github.com/Przemotar/hubdeck/discussions) or
  the [Discord](https://przemotar.github.io/hubdeck/discord).
- Anything you prefer not to post in public: przemotar+hubdeck@gmail.com
- Code: see [CONTRIBUTING.md](CONTRIBUTING.md).

## Support

HubDeck is free and open source. If it gave your deck a second life and you want to say thanks,
you can [sponsor me on GitHub](https://github.com/sponsors/Przemotar) or [leave a tip on Ko-fi](https://ko-fi.com/przemotar)
(card, Apple Pay or Google Pay). A star on GitHub or telling other deck owners about
HubDeck helps just as much.

## License

HubDeck is licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. Unless you explicitly state otherwise, any contribution
you submit for inclusion in this project, as defined in the Apache-2.0 license, shall be dual
licensed as above, without any additional terms or conditions.

Third-party icons and fonts keep their own licences (Lucide ISC, game-icons.net CC BY 3.0, IBM Plex
OFL): see [NOTICE.md](NOTICE.md).

## About

Made by **Przemek Tarkowski** (przemotar+hubdeck@gmail.com), from scratch: the USB protocol of
every module was worked out and checked on real hardware, then the app was written around it.
It was built with [Claude Code](https://claude.com/claude-code) as the main tool; the story, the
numbers and the decisions are in [docs/CASE-STUDY.md](docs/CASE-STUDY.md).
