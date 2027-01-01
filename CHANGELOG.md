# Changelog

## 1.1.2

- **Covers that left the keys blank show up now** (found by an Apple Music listener). Some players hand over a cover HubDeck could open but not draw: the
  keys went dark for three seconds at every new song. I don't have Apple Music here, so tell me if yours still does it.
- **On a Mac with macOS 27.3 or later, HubDeck tells you how to allow it.** The Mac no longer adds a program to the Accessibility list by itself, and
  without it shortcuts, typing and scrolling do nothing. Not tried on a 27.3 Mac here: tell me what you see.
- **Linux: turning the volume no longer holds the deck** (found by Kengetsu). Every step of the knob waited for the system before anything else could move.
- **A problem you report tells me more.** The newest errors were cut off the end of your message. Now the newest stay, each one once, and so do the
  modules that dropped off USB.

## 1.1.1

- **"What's new" now tells you what 1.1 brought.** It stayed shut after the update to 1.1.0, so you may have missed it: more than one hub, lamps on a knob,
  Twitch and more, each shown on a moving deck, with a button that takes you there. Skipped a few versions? You see them all, newest first.
- **Write to me from HubDeck, no GitHub account needed.** *Feedback* opens a short form: something is wrong, an idea, or what you like. With a problem your
  version, modules and last errors go along if you leave the tick on; you can look at them first.
- **A feature shows what it does** in a small moving picture, when HubDeck asks whether to keep it on and in *What else can it do?*.
- **The question about the daily report is one short card**: what it sends, what it never does, and yes or no in one press. The whole report is one press away.
- **When a key does not work, the window says why in plain words**, with the key's name and a button to where it is mended. It stays until you close it.
- **The first start shows each step in a small moving picture**, and at the end what HubDeck does by itself.
- **The version you have stands under Settings**, on the left. Press it for what's new; when a newer one is out, it says so there.
- **If your graphics driver ends HubDeck twice, it leaves the graphics card alone** until the next version and says so. The scenes behind the keys
  are off then, everything else works.
- **Build my deck step by step speaks your language**: its ideas were in English only. In Japanese the deck itself does, too.
- **A coffee cup beside Feedback**, for who wants to buy me one. HubDeck is free and stays free.
- **The plain dial is now everyone's**, not only a new deck's, unless you picked a look for the dial yourself in 1.1. Like the steel one better? Look >
  Icons and text > *Volume on the dial*.

## 1.1.0

- **More than one hub** (several of you asked). Up to eight, each with its own name, lights, profiles, pages, scene and screensaver, turned the way
  it stands. They are above the deck in the window: click one, or press a key on it. If a program has a profile on two hubs, both change. With one
  hub nothing looks or works differently. We have only one here, so tell me how two or three do.
- **Lamps on a knob, without Home Assistant**: Elgato Key Light, Philips Hue and Govee. Turn for the brightness, press and turn for the warmth or the
  color. It all stays on your network.
- **Twitch**: chat, clips, ads, title, markers and more. You make a free app of your own on Twitch once; the window takes you through it in about
  three minutes. The lamps, Twitch and the recorders below (all but OBS) were tried against stand-ins only: tell me if yours does not work.
- **Save a clip, with proof.** The key starts the save in NVIDIA, Medal, Game Bar or OBS and says *saved* only when the file is really there.
- **Your camera on knobs** (Windows): zoom, brightness, focus and warmth, also while a call or OBS uses it.
- **Hold an empty key and it keeps the place you are at**: the page in your browser, the folder or the program. The key gets an icon and
  a name. Press it later and you are back: a tab that is still open comes to the front, a closed one opens again. Pages work in Firefox,
  Chrome, Edge and their relatives on Windows; on a Mac and on Linux it keeps the program.
- **A key now says what is going on.** While a program takes its time to open, a light runs round its key, and a second press does not
  open it twice. When something did not work, the dial says why.
- **One key can show two things** (asked for by heakasr, #46). Give a clock, a sensor, the weather or another live value to a key's hold: it
  is on the key while you hold it, and your own picture is back when you let go. Or let it stay until you hold the key again. A double press
  switches it. A hold you set up before keeps doing what it did; *Picture on the key* in its settings changes that.
- **A new scene: Teardown.** The deck with its lid off: a copper coil, a relay, a glowing tube, an opened chip with gold wires, and a moth.
  Press a key and its part answers. It has a picture of its own on the dial.
- **Turn through your pages, and put them in your own order** (by @redaws00, #44). Give *Next page* to a knob, a roller or the dial: one
  way goes forward, the other back, and the dial says which page you are on. In the window, drag a page's tab to move it.
- **The plain dial is the start for new decks** (you voted for it on Discord). Pick a sound device, a mode, a profile or a page and it now
  shows what is next to it, on a smooth turntable, where it had one word. Your own deck keeps the look it has; steel or plain is in Look >
  Icons and text.
- **What the dial tells you looks like the rest of it**: a call, a download, a timer, a question or a problem has a solid icon and a ring of light.
- **A new song's cover and colors come from music programs only** (Wesley on Discord). A YouTube video or a Twitch stream no longer changes
  your deck. Want it back? Look > Motion > *New song shows its cover*. A knob with a color of its own now keeps it.
- **Voicemod's Stream Deck plugin shows its voices and sounds** in the key's settings (found by Helium.exe on Discord). Their lists stayed empty; other
  plugins made the same way get theirs, too.
- **Small things for your keys**: a counter whose number OBS can show, network and disk traffic, a window put in its place, one step of a volume on a plain
  key, a ready deck for PowerPoint, the battery of a mouse or a wireless pad, and the frames your OBS stream loses.
- **Search knows more words**: "volume mixer", "cpu temp" or "world clock" now find what HubDeck has.
- **OBS keys tell the truth from the start.** A key for a source or a filter knows whether it is on before you press it, and it keeps up when
  you change the scene collection. If OBS closes while it records, the key no longer says it does. And no more error about a source without sound.
- **Linux: a .deb and an .rpm** (asked for by Kengetsu on Discord). No more building from the source: the package brings the rule that
  lets you use the deck, and updates install from the window. For Ubuntu 22.04, Debian 12, Fedora 43 and newer. Still experimental.
- **Privacy**: the coffee button on the card from me now counts how often it is pressed a day, and nothing about who. If you send usage
  reports, HubDeck asks once whether they may also say which windows and cards come up and what you press in them. The reports now also say
  what failed and how (a kind of module, your system's error number), so faults can be found without asking you. All of it is in PRIVACY.md.

## 1.0.1

- **Your own picture or GIF on the dial stays there during a call.** "Mic is on" now covers it for 8 seconds, so you can still mute, and
  then the picture is back (Pixie, Theros and CaptainBrazuca on Discord). A dial without a picture stays the mute for the whole call,
  as before.
- **A GIF on a second dial moves** (found by CaptainBrazuca).
- **Click the dial in the window** to get to the switches for what may take its screen: a call, a timer, a new song.

## 1.0.0

**HubDeck 1.0: nearly everything you see is new.** The window, the scenes, the icons, the dial and the way you change your deck. And your
deck now helps without being asked.

### A new window
- One search finds everything, all the looks are in one place, and there is a light and a dark theme.
- **A new start**: HubDeck builds your first deck from the programs you use. You try up to five things on it and say what stays.
- *What else can it do?* shows what is worth knowing. Anything the deck does on its own can be switched off there.

### A new look for the whole deck
- **Every scene is new**: there are 19, most of them drawn from scratch. They move behind your keys, react when you press, and most reach
  the dial too. Any of them can be your screensaver.
- **Every icon is new**: solid enamel, glass or clay, or plain lines if you prefer.
- **The dial is new**: it looks like machined metal, follows your hand, and a shutter closes when you mute. One switch brings back a plain look.
- **Mochi**, the little pet for your dial, has been redrawn and dances to your music.
- Pages slide across the keys, and a new song shows its cover.

### A new way to change it
- **Change something** sits next to your deck, with looks, ready-made keys and decks for your programs. You try every change on the real deck
  first, then keep it, see another version or undo it. You can also go back to how things were before any recent change.
- **The assistant is new.** If you have Claude Code, just say what you want: "darker and fewer keys". It makes two or three versions, and you
  try them on the keys and pick one.

### Smoother
- Moving scenes run at 24 frames a second, on the keys and on the dial.
- Much of the engine that draws the deck was rewritten to get there. It uses about as much of your processor as before.

### What your deck does on its own
- **The dial shows what matters right now**: a call (press to mute), a screenshot (press to paste), a finished download, a timer, a new song.
- **When a program starts to play, a free knob becomes its volume** and lights up in its color.
- **The key you usually press next lights up.** It learns this on your computer, and nothing is sent anywhere.
- **Hold a key and turn the dial** to set that program's volume or that lamp's brightness.

### New keys
- **A piece of your screen on a key**, live, even when the window is covered (Windows).
- **Open windows** as live pictures: press to switch to one, hold to peek at it (on a Mac you see their names). **Desks** put one set of
  windows away and bring back another (Windows).
- **Arrange windows**: your screen appears on the keys, and you press where the window should go (Windows).
- **Someone is here**: one key mutes the computer and hides your windows.
- **The last things you copied** (Windows), and **your Claude Code sessions**, including the one that is waiting for you.

### Also
- Home Assistant keys can change their icon, label and color with the state.
- More Stream Deck plugins work, including ones that draw their own layout.
- **On a Mac**: scenes run at 24 frames a second there too, also while the Mac is busy. The keys that switch speakers and
  microphones work, and *Someone is here* hides your programs and brings them back.

## 0.2.9

- **HubDeck no longer ends again and again on a computer whose graphics driver fails on a scene** (seen with an Intel card, about
  10 seconds after every start). It remembers what the driver failed on and leaves it out, and on Intel cards under Windows
  scenes are prepared when you pick them, not in advance.
- **The volume of one app works on every sound output**, not only the default one, for example with SteelSeries Sonar
  (wesburch, #41).
- **A Mac should take the deck back by itself after sleep** (sotomskir, #35).
- **Connect Claude Desktop works with the version from claude.ai on Windows**, and its badge tells the truth (#37).
- **Other programs and plugins can run your controls and actions**, if you switch it on in Settings > Plugins (CatJak, #40).
- **Linux**: an app keeps the volume you set when its player starts a new track (sniperdev, #38), and a timer rings
  (sniperdev, #39).
- **Reports for a bug or a crash** leave out the account's name when it has a space in it, and serial numbers wherever they
  stand; a module that is pulled off no longer fills the log.

## 0.2.8

- **Help improve HubDeck, only if you say yes.** After a few days HubDeck asks once whether it may send a weekly
  report: which of its presets, screensavers and actions are used, and what breaks, by the place in the code. You see
  the very report before you decide; your texts, names, apps and files are never in it. A no, or switching it off in
  Settings > Help, deletes what was sent. Without a yes nothing is counted or sent. PRIVACY.md has the whole list.
- **A crash report can be sent with one click**, after you have read it, without a GitHub account.
- **Homebrew**: `brew install --cask przemotar/tap/hubdeck`.
- The uninstaller can run without a window (`winget uninstall --silent`).

## 0.2.7

- **Clockwork, a new preset for the whole device**, in Deck look. A brass watch movement runs at the edges of
  the keys, behind your icons; its balance wheel swings on the dial, behind the clock, the volume or Mochi;
  knobs, faders and the edge glow in brass. A press winds the train, and the lights flash with it.
- **Cyber rig and Fuji and sakura are drawn anew.** Cyber rig is now the engine hall inside a computer
  as big as a cathedral: fans, a tank of glowing coolant, pulses running to the processor and three
  small robots on duty; a press is an overload that runs along the traces. Fuji and sakura is the same
  view come alive: the mountain, the gate and the blossom mirrored in a lake, a boatman with a lantern,
  and a day that turns from dawn to dusk in fifteen minutes; a press shakes petals loose and they float
  on the water. A profile that wears one of them shows the new one by itself.
- **Monitor controls** (Windows, by @CanDoAnything, #21): switch a monitor's input and set its volume from a
  key, a knob or a fader, over DDC/CI; monitors are listed by name.
- **Linux, a big step** (by @CatJak, #29): passwords and tokens are kept (Secret Service, KWallet), hotkeys
  with modifiers, lights to the music, switching the sound output, the monitors' brightness on KDE Plasma,
  and the hardware sensors.
- **HubDeck starts at once when the password store is locked** (Linux): the window, the tray and the deck
  no longer wait for its password, and a service whose password could not be read says why.
- **Dates and hours as your computer writes them** (#33): the screensaver's clock and `{date}` and `{time}`
  in a label show 12/16 and 4:05 PM where that is the habit. Settings > Text on the deck can fix either.
- **Mac: the Dock icon can be hidden** (#32), in Settings > General > Startup; HubDeck stays in the menu bar.
- **A key you hold ends when you let it go, whatever the deck shows by then.** When a page or a profile changed
  while "talk while held" was down, or the keys module dropped off USB for a moment, the microphone stayed on; a
  Stream Deck plugin's key could act on a page where nobody had pressed it. "Talk while held" also works as a
  key's hold gesture now.
- **The lights and the dial come back at the first touch** after the screensaver or dark screens; the lights
  kept the screensaver's colour, or stayed dark, until something else changed them.
- **Opening a program no longer stops the moving keys**: Windows takes 30-160 ms to start one, and over two
  seconds for a network folder that is not there.
- **Two monitors changed at the same time both follow** (brightness): the second one's change could get lost. A
  knob for one monitor goes on from what "All monitors" has set, and a monitor that does not answer no longer
  slows the deck.
- **Less work for the processor**: a moving scene costs the keys' drawing a third less, and behind dark screens
  (a locked computer, the night) HubDeck rests.
- **Presets switch on without a pause**: all of them are prepared in the background now, not only some, and the
  big seasonal ones only in their season, which saves about 100 MB of memory.
- **Plugins**: one that sets its key's picture itself no longer flickers at a press; one that crashes now and
  then over weeks is always started again; several local scripts can listen to the deck at once.
- **What you change in the window stays where you made it.** A label typed on one key and another key picked right
  after it, in the window or on the deck, put the first key's action over the second. In a profile's settings,
  "Fill empty keys" and then a new name took the filled keys away, and a name or a colour was lost when the panel
  was closed by a click beside it or Esc. Deck look and the key editor, left open while the deck went to another
  profile, could write one profile's keys into the other.
- **A Stream Deck plugin that answers late no longer changes another key**: when the deck had gone to another
  profile meanwhile, its settings could replace those of whatever key stood at that place.
- **A pinned deck stays on its profile during a call**, and after a call the deck goes back where it was also when
  profiles do not follow your apps.
- Picking another profile ends a try of a ready-made one or a draft; "next profile" and "previous profile" skip
  drafts and the ready-made ones that are not switched on; a plugin that crashes takes its picture and lights off
  the deck; a two-state Stream Deck key comes back from another page as you left it; "Preview on the deck" shows a
  preset picked as the screensaver.
- **The first minutes**: the deck the tour makes really becomes your home profile; its app keys are filled from the
  apps installed here when few were seen in use yet, with whole names ("Chrome", not "Google Chrom"); "What's new"
  no longer opens over the guide of somebody who has just installed HubDeck. Without a deck the welcome says what to
  check, and HubDeck tells you while the official MasterHUB app runs beside it.
- **Profiles in a shared folder** (OneDrive, Dropbox): a change from your other computer is always noticed, and a
  file caught half copied no longer makes its profile disappear.
- Going to sleep, shutting down or quitting waits for the picture on its way to the keys before it hands the
  deck back, and a computer that wakes for a moment and sleeps again leaves the deck alone.

## 0.2.6

- **Two new presets for the season**, in Deck look:
  - **Christmas: Gingerbread Village**: gingerbread people skate on a pond in a village baked for
    Christmas, a lit train crosses the hills, and somebody slowly eats the cookie moon. A press
    dents the dough and throws up sweets and icing sugar.
  - **New Year: Midnight over the River**: fireworks over an old town, shining in its winter river;
    once a round the windows go dark for one great golden willow. A press sends up a rocket of your
    own. It leads the list from Dec 27 to Jan 2 and waits in "Out of season" until then.
  - On a Windows PC without a Vulkan graphics driver these two are not offered: DirectX 12 takes
    minutes to prepare them.
- **The living deck moves more smoothly in its richest presets.** The parts of the picture hidden
  behind the key frames are sent plain, so a picture is 12-20 % smaller and more of them fit through
  the keys' USB each second (Aurora over the Spruces: about 23 instead of 19.5). Nothing you can see
  changes.
- **Faders that lie still stay still** (#19). A slider resting between two values reports both in
  turn, and HubDeck took each report for a move: the volume flickered and the window kept jumping to
  that fader. HubDeck now learns how much each fader shakes; your hand is followed step by step, and
  0 and 100 are always reached.
- **The lights go out when the computer does** (#22): knobs, faders and the base's edge turn dark
  before Windows sleeps, shuts down, restarts or you sign out, also where USB keeps its power.
- **The lists of installed apps go to the last app** (#28); they were cut after 80, around "H" on a
  PC with many programs.
- **A clock for other places** (#25): the Clock action has a time zone, and "Also show" puts a second
  place on the same key, with +1 when it is already tomorrow there.
- **Start a new page from one you have** (#20): the "+" beside the pages copies the keys of any page
  from any profile.
- **Your own picture or GIF as the screensaver**, across all 15 keys.
- **The living deck no longer stumbles and stops after days.** On a computer that is never turned off
  the scenes began to move in jerks after about three days, ran too fast after six and stood still
  after ten to twelve. A scene now starts anew now and then, while nobody is at the computer.
- **Memory no longer grows while the living deck runs for days.** NVIDIA's driver keeps a note of
  every picture until a program closes the graphics card; HubDeck now opens it anew now and then,
  while nobody is at the computer.
- **Linux**: hotkeys keep their Ctrl, Shift, Alt and Super (#23, thanks CatJak); the udev rule grants
  access (#17) and comes inside the .deb and .rpm packages; modules are placed in their slots (#18,
  both thanks to sniperdev).
- The diagnostics file says how many reports each module sent and how long the computer has been
  idle, to find what keeps some computers awake (#26).

## 0.2.5

- **Four presets for the season**, in Deck look:
  - **Christmas: First Star Window**: Christmas Eve from inside a warm cottage, a lit tree in the
    snowy yard and the first star over the village church. Snow settles on your icons, and a press
    knocks it off with a shower of tinsel.
  - **Christmas: The Tree in the Room**: a whole lit spruce in a dark room, snow past the window,
    presents and a candle; a press sends a warm pulse along the lights and swings the baubles.
  - **Winter: Aurora over the Spruces**: a slow green aurora over snowy spruces; a press sends a
    surge along it.
  - **Winter: Frost Pane**: winter twilight through frost-laced panes; a press melts the frost on
    that key's pane and it slowly freezes back.
- **Seasonal presets lead in their season and fold away outside it.** In their season they come
  first in Deck look, each with its season's mark (a leaf, a ghost, a star, a snowflake). Outside
  their dates (autumn Sep 1 - Nov 30, Halloween Oct 1 - Nov 5, Christmas Dec 1 - Jan 6, winter
  Dec 1 - Feb 29) presets and screensavers sit in a closed "Out of season" row, still there to
  pick; a key's "Next screensaver" skips them. Snowy night is back as a winter screensaver.
- **NVIDIA readings can no longer end HubDeck** (#15): the graphics card's temperature and load are
  read in a small process of its own. If the driver crashes it after the computer wakes, HubDeck
  keeps running and starts a new reader a few seconds later.
- **Linux, experimental, from source** (thanks zamber, #14): HubDeck builds and drives the deck on
  Linux; `hubdeck cli doctor` checks the setup. No Linux installer yet.
- The living deck waits a little longer for a slow graphics card instead of dropping a frame, and no
  longer stops when a frame's read-back was left unanswered.

## 0.2.4

- **An Audio device key with a second device shows both**: the device in use big and green, the
  other small and dim beside it, on the key's own background, so you see at a glance which one
  plays.
- **Audio device keys survive Windows renumbering your devices.** After a big Windows update the
  speakers' name lost its number ("2 — Realtek(R) Audio") and a key saved with the old name found
  nothing; a saved device is now found without that number. The profile check also marks a
  "Switch with" device that is no longer there.
- **Mirror the icon** (#10): Edit look > Icon has a switch that flips a key's icon, emoji or
  picture left to right.
- **The living deck survives a lost graphics card** (#15): after the computer sleeps, Windows can
  take the graphics card away from HubDeck. HubDeck now notices, keeps the deck running without
  the scene's effects for a moment, and builds them again on the card; before, a lost card could
  end the app. The log says when it happens.

## 0.2.3

- **A second keys module and a second dial get controls of their own** (#7): the second keys module
  is Key 16-30 and the second dial is Dial 2, set up in the window like the first. Each module keeps
  its actions by its serial number, as knobs, faders and rollers already did in 0.2.1. The living
  deck's preset and the screensaver stay on the first keys module; the second shows its keys, and
  goes dark while the screensaver runs. Not tried yet on a deck with two keys modules or two dials:
  tell us how it goes.
- With two keys modules the living deck no longer runs twice as fast, and neither module misses
  pictures (they shared one queue before).
- Settings > Diagnostics asks you to mark a light even if only part of it did something else.

## 0.2.2

- **Settings > Diagnostics: check a module yourself.** Pick a module and run its test: every light
  (or the whole screen) shows red, green, blue and white and goes out, then each light comes on alone.
  If one stays another colour while the module takes every command, it is the module's hardware, not
  HubDeck. Below it: the controls light up as you move them, what the module reports (firmware and its
  saved settings), and what happened to it in the last hour (disconnects, failed pictures). **Copy
  report** or **Report on Discord** sends all of it, without serial numbers. Nothing is saved to the
  module.
- **Report on Discord** in Feedback: no GitHub account needed. Your version, system, modules and last
  errors go to the clipboard; paste them in #help.
- **A new version tells you it is out** with a notification (Settings > Updates).
- **Errors show in HubDeck's own window**, not in a system message box.
- **Home Assistant keys change the moment the light or switch does**: HubDeck now listens to Home
  Assistant instead of asking every 2 seconds.
- **Audio device: Switch with.** Give the key a second device and one press switches between them,
  speakers and headphones for example.
- The deck assistant no longer suggests keys for services you have not connected.
- The music tuning in Lights shows only while the lights follow the music.

## 0.2.1

- **Two modules of the same kind on one base** (#7): a second knobs, faders or rollers module gets
  controls of its own (Knob 4-6, Fader 6-10, Roller 3-4), set up in the window like the first. Each
  module keeps its actions by its serial number, so taking one off never hands its actions to the
  other. A second keys module or dial still shows the same as the first. Not tried yet on a deck
  with two modules of a kind: tell us how it goes.
- **Stream Deck actions with more than two states show the right one** (#11, by sotomskir): Google
  Meet's mic showed "muted" while you were live.
- **Previewing a preset in Deck look lights the deck in its colours**: the edge, knobs and faders
  take the preset's colours while you try it, not only after Apply.
- **Reduce motion is gone.** In 0.2.0 it could switch itself on when Windows' animation effects
  (or macOS's Reduce motion) were off, and then the deck stood still. Every deck moves again.
- A key for a screensaver taken out in 0.2.0 (code rain, night sky, waves, big clock) no longer
  stops a profile from being saved through the API or the assistant.
- A module in a slot you have never used no longer shows up on top of one you arranged yourself.

## 0.2.0

- **The living deck.** The keys module can be one picture instead of fifteen squares: a scene drawn
  live behind your icons, seen through the key windows, moving all the time, and a press does
  something in it (leaves thrown off a key, a gust through the cherry blossom, koi swimming up for
  food). Click **Living deck** under the deck in the window: **Deck look** shows the presets and your
  deck live, the deck shows a preset while you try it, and nothing is kept until **Apply**. Twelve
  presets: Hollow Hill and Lantern Hollow for Halloween, Golden autumn, Mushroom hunt, Fuji and
  sakura, Koi pond, Tokyo Rain, Code rain, Synthwave, Cyber rig, Nebula and Spectrum (it follows what
  plays on your speakers; HubDeck listens only while it is on and records nothing). Mushroom hunt,
  Fuji and Koi pond are drawn for a deck lying flat or standing upright. **Keys** in the same view
  gives every key a style and a light on the icons that stay when you change the preset; **Save as
  mine** keeps your own. The scenes are drawn by the graphics card at up to 24 pictures a second; a
  computer without one HubDeck can use gets the deck without them, and the window says so.
- **A preset colours the rest of the deck**: the base's edge, the knobs and the faders take the
  preset's colours. A light you set yourself on one of them stays yours; each can go back to the
  preset with one click.
- **Screensaver**, beside Living deck under the deck: after the minutes you set, a scene across all
  15 keys (aurora, aquarium, lava lamp, fireplace, summer night, neon rain, haunted night) or any of
  the presets, each tile with a moving preview. The dial can show a clock and the lights breathe in
  the scene's colour meanwhile. One for every profile or a profile's own, and **Preview on the deck**
  for 20 seconds. Using the window ends it. The code rain, night sky, waves and big clock screensavers
  are gone; a profile that had one gets the aurora.
- **Lights to the music** moved under the deck, beside Screensaver: on, off and how they follow the
  beat.
- **A look editor for keys**: Edit look in a key's Look panel has Templates, Background, Icon,
  Label and Extras (patterns, a badge, a frame, motion such as pulse, shine or glow), and styles
  that draw the whole key one way (film, glitch, neon tube, glass, pumpkin). **Full editor** opens
  the key on the whole window with the icon library; drag the icon or the label, and edit several
  keys at once.
- **A key's look can follow what happens** (When): CPU or another value over a number, music
  playing, the microphone muted, an app in front, a time of day; and a label can show a value (CPU,
  memory, temperatures, the time, the song playing).
- **Icon packs both ways**: a `.streamDeckIconPack` opens with HubDeck (double click or drop it on
  the window), and the full editor saves a key as a PNG or a page as an icon pack. A profile can
  have its own style: new keys in it start in that look.
- **Sharper keys.** Every picture goes to the keys in full colour; moving keys used to be sent at a
  lower quality that halved the colour. Only the keys that changed are sent.
- **Smoother moving keys**: several pieces of a picture are in flight at once instead of one after
  another, so a fuller picture still goes out sooner, and moving keys keep their own pace. On the
  same deck (22 GIFs and Mochi on the dial), 0.1.12 -> 0.2.0: the GIFs 15.9 -> 20.0 pictures a
  second, Mochi 20 -> 25; a deck moving on every key went from 10.9 to 22.2.
- **The window keeps up with the deck**: the keys in the window move up to 25 times a second (about
  8 before), and a change of a key's action shows there at once (#9).
- **A key that calls a web address or asks an app no longer holds the deck**: a call that waited
  (a local app that was not running held it about 2 seconds) now runs beside it.
- **What's new** comes up once after an update (this one shows the living deck); it is also in
  Help and feedback.
- **A new icon**, and **Join the Discord** in Help and feedback.

Measured before the release (Windows, the release build, that deck): 12.0 % of one CPU core (7.2 %
in 0.1.12: more pictures, in full colour), memory flat. With the graphics card in use HubDeck holds
about 440 MB (64 MB in 0.1.12), most of it the card's driver.

Join the [Discord](https://przemotar.github.io/hubdeck/discord) to rate the presets and vote on
what comes next.

## 0.1.12

- **A multi action switch shows the right side after a restart** (#10): when its first press sets
  something HubDeck can read (an audio device, mute, a Home Assistant light, OBS), the key shows
  what Windows really has, also after a change made outside the deck. Anything else keeps its last
  side across restarts, for each profile.
- **The volume knob follows the speakers you switch to** (#10): after switching from speakers to
  headphones it kept turning the speakers.
- **Start with Windows is in Settings > General > Startup** (#10), the same switch as the tray
  icon's. HubDeck also renews its startup entry at every start, and the log says whether it is on.
- **Paste look** (#10): right-click a control > Paste look, or Ctrl+Shift+V, puts the copied
  control's colors, LED color and effect, and style on another one; its action stays.
- **More ways to style a key** (#10): the label at the top, middle or bottom over the icon (as on
  Stream Deck), the label's size, a small or large icon, and emoji as icons (Change icon > Emoji).
- Fixed a crash at start that could happen when an app was in front while HubDeck started.

## 0.1.11

- **Uninstall a plugin** (#8): Settings > Plugins and the plugin's card in the Plugins tab have
  Uninstall. It stops the plugin and deletes its folder; the question first names the keys that
  use it. Those keys stay where they are and say the plugin is missing instead of doing nothing.
- **A key's picture in the window follows the deck** (#9): a clock, a GIF or a counter on a key
  changes in the window too, instead of keeping its first picture.
- **Questions come up in HubDeck's own window**, with the button named for what it does: Delete
  profile, Delete page, Uninstall, Restore backup, Go back, Remove icon pack, and an import that
  runs programs.
- **Deleting the home profile makes your next own profile home**, instead of an assistant's draft
  or a ready-made one.
- **Big plugins install from the catalog**: the download had 5 seconds in all, too little for a
  59 MB plugin such as VTube Studio; it now waits up to 10 minutes and says when GitHub did not
  answer. A catalog plugin says on which system it was tried in HubDeck.

## 0.1.10

- **Picking a profile only switches to it.** A click in the profile list, on a tab or on the deck
  no longer makes that profile the one HubDeck starts with. The house button in a profile's row
  sets the home profile; turning Auto-switch off does not change it either. A game's or an app's
  profile still hands the deck back to the profile you picked last.
- **The profile list is grouped:** Home, Your profiles, and For apps and games (the ones that
  switch in by themselves); Ready for your apps is folded until you open it. The home profile is
  the first tab in the top bar.
- **Closing the window keeps what was open in it.** The X hides the window; coming back within
  10 minutes finds it as you left it, and only after that is its memory given back.
- **A draft you were trying is offered back after a restart.** If HubDeck restarts while an
  assistant's draft is on the deck, the window says so, with Put it back, Use this and Not now.
- **Show on the "made a profile for ..." banner** scrolls to the new profile and lights it up; with
  the profile list already open it used to do nothing.
- The log counts the calls HubDeck makes to other services, by address, once a minute.

## 0.1.9

- **Spotify no longer runs out of requests.** With a Like key on screen HubDeck asked Spotify every
  3 seconds, about 2400 times an hour, and after half an hour Spotify made the app wait. It now
  asks when the song changes and every 30 seconds otherwise, about 160 times an hour, and the log
  counts the calls.
- **Right-click a key, knob, fader or the dial** in the window: Copy, Paste, Clear with their
  shortcuts, and Open page on a page key.
- **Try a ready-made profile before you add it.** New profile > Ready-made shows it on the deck
  with Add and Back; nothing is saved and your home profile stays until you press Add.
- Picking a profile while another one is on the deck for a try ends the try.

## 0.1.8

- **Move keys by dragging them** in the window: drop a key on an empty
  key to move it there, on another key to swap them. Press, hold and double press go together, and
  Ctrl+Z puts it back.
- **Double-click a page key** in the window to open its page there and on the deck (Next page and
  Previous page keys too).
- **Copy and paste of keys is reliable.** Pasting on several keys quickly could lose all but the
  last paste, and the copy could take a key selected before.
- **Live values on a page opened from the deck** load at once; before they could stay at "…"
  until the window opened that page.
- **Stream Deck plugins that draw their own pictures show them.** The HWiNFO plugin's keys kept the
  plugin's logo with a sensor picked: HubDeck refused its pictures over a space in their data.
- **Plugin keys start without a label**, as in Stream Deck, and a plugin that draws its own title
  gets the key's label as that title: type "CPU" and the HWiNFO plugin shows "CPU" instead of a
  long sensor name. The label HubDeck used to put on plugin keys by itself no longer covers them.
- The Plugins tab says what to turn on in HWiNFO before its plugins show any sensors.
- When LibreHardwareMonitor gives no readings, the log says why (no answer, or which sensors it
  had), so a diagnostics file shows where it stops.

## 0.1.7

- **Lights to the music.** The base's edge flashes with the beat of whatever plays (Spotify or any
  player) and glows with how loud it is: pick "To the music" as the lights style, or as a
  profile's edge effect. HubDeck works out the tempo and flashes on the beat it predicts, so the
  light comes with the kick, not after it; snares and claps flash whiter. Settings > Lights >
  Lights to the music has four presets, how dark it goes between beats, from how loud it lights
  up, and How early, set with an 8-second metronome test. The knobs and the faders can flash too
  (off by default). HubDeck listens to the computer's sound only while a light uses it; nothing
  is recorded.
- **LEDs and pictures go out faster.** Colors and pictures no longer wait for HubDeck to finish
  reading the controls: an LED color takes about 8 ms instead of 35, a key picture 15 instead of
  35, a dial picture 7 instead of 28.
- **The faders no longer drop off** while the edge follows the music: the knobs' and faders'
  rainbow changed color up to 50 times a second, more than their firmware takes.
- The screensaver runs at an even 15 frames a second (it was 11-13).
- An app-state key with its own icon keeps it and shows the state in its color.
- For your own scripts and apps: `GET /api/leds` tells what each module's LEDs show now.

## 0.1.6

- **CPU temperature and AMD or Intel GPUs with a current LibreHardwareMonitor.** Its version 0.9.5
  stopped publishing readings the way HubDeck read them, so these keys showed "-". HubDeck now
  reads LibreHardwareMonitor's own web server: turn on Options > Remote Web Server > Run in it.
  Older versions keep working as before.
- **Microsoft Store apps keep their icon** on a key after they update (Spotify lost its logo when
  it went from 1.304 to 1.305), and their keys no longer say "Not found on this PC".
- **The deck assistant uses your Spotify playlists**: playlist keys get your real playlists instead
  of empty "Playlist 1" keys and a request for links. It keeps an app's shortcuts in that app's
  own profile (a shortcut goes to the app in front), and keys it fixes later get the app's icon too.
- An app's own updater that leaves a copy running under a backup name (`app.bak-….exe`) counts as
  the same app in "apps used most".

## 0.1.5

- **Spotify Like and playlists work again** (#4). In March 2026 Spotify changed its Web API for
  apps like the one you connect HubDeck with, and Like answered "Forbidden". HubDeck uses the new
  endpoints, and after "Too Many Requests" it waits as long as Spotify asks. Nothing to set up
  again: your connection stays.
- **Connecting Spotify, step by step** (Settings > Connections > Spotify): why it needs an app of
  your own and Spotify Premium, a button to open Spotify's developer dashboard, the address to
  copy, then your Client ID. Once connected it says which account it is and warns if Spotify
  reports no Premium.
- **Stream Deck plugins work right after HubDeck starts** (#5). Plugins learn which of their keys
  are on screen; HubDeck told them only when the profile changed, so with Auto-switch off their
  keys (Discord mute and deafen, for example) did nothing after a restart until you edited a key.
- **Any module in any connector.** The window knew 88 module-and-connector positions, the ones
  Cooler Master's app knows. The other 42, many where a module hangs over the base's edge (keys
  above the base, for example), are worked out from where the connectors sit: the window draws
  the module where it is, and the pictures on the keys are turned the right way. In Edit layout a
  module can hang over the edge too.
- Mochi keeps its name and body when a key takes it off the dial and puts it back (Discussions #3).

## 0.1.4

- A **Plugins** tab in the top bar: about 300 Stream Deck plugins that install with one click, from
  three sources (the open ones on Elgato Marketplace, the OpenAction catalog and GitHub
  repositories that publish a plugin file), with filters (source, this computer, dial and knobs,
  tried in HubDeck, category), search and sorting. Only plugins that can be installed are listed:
  every repository and download is checked daily. After Install, **Use it** opens the deck with
  the plugin's actions open in the library (plugins sit below the built-in groups). A plugin's group in the library shows the plugin's own
  picture, as in Stream Deck.
- Dragging an action onto a key works again on Windows (broken since 0.1.3).
- Plugin settings pages fit the panel: no fields past its edge, no empty space under them.
- Plugins written in .NET start: HubDeck now tells plugins the system's version, as Stream Deck
  does (Windows Display Settings stopped at once without it).
- **Text on the deck** (Settings): any font on your computer for the text on keys and the dial;
  letters HubDeck's font lacks (Japanese, Chinese, Korean) come from a system font instead of
  empty boxes.
- **Japanese** built in, and language files of your own (Settings > General > Make a language
  file).
- **Mochi with a body of your own**: pick a picture for the dial pet's body; its eyes, mouth, moods
  and every reaction are drawn over it. The picture keeps its own shape (a PNG with a see-through
  background for a cut-out). Fit shows it happy, petted, hungry and asleep, large; drag it, size it, Reset. Mochi has one body: its settings on the dial and on the key that brings it show the same picture. A picture
  set on the key that puts Mochi on the dial is its body there too.
- While the deck shows its screensaver, the window shows the keys as they are set and says so,
  with End; a click on the deck in the window ends it.
- Deleting a profile or a page, restoring a backup, going back a version and removing an icon pack
  ask first and wait for your answer; before, they went ahead without the question. A deleted
  profile is in Settings > Backups ("before delete"), and from now on a deleted page too.
- Get started no longer shows the tour's big button for a moment when it opens.

## 0.1.3

- Stream Deck plugins from where you have them: the catalog in Settings > Plugins now also lists
  the 300 most downloaded plugins on Elgato Marketplace, most downloaded first. 36 of its top 100
  publish an open plugin file and install with one click; the others say they come only through
  Elgato's app.
- Plugins your Stream Deck app already installed show in Settings > Plugins; "Use in HubDeck"
  copies one. Plugins Elgato encrypted for its own app say so (they cannot run anywhere else).
- Open a `.streamDeckPlugin` with HubDeck (Windows lists it under Open with, without taking these
  files from Elgato's app) or drop it on the window: HubDeck shows what it is and installs it when
  you say so.

## 0.1.2

- Stream Deck plugins from the catalog: of 33 popular ones checked, 26 now start and draw on
  Windows, and the catalog marks them "tried in HubDeck". Fixed on the way: plugins with a build
  per target, zips made on Windows or zipped twice, manifests with a byte order mark, plugins
  with pre-releases only, releases with one file per system (the Windows build is picked), and
  plugins that send binary messages. A plugin made for another system, encrypted for Elgato's
  app, or one that drives a device of its own says why it cannot run.
- Plugins end with HubDeck on Windows, also when HubDeck crashes, and stopping a plugin ends
  everything it started.
- A timer that ran out blinks red on its key; one on another page or profile shows in the window
  with Stop. The same key on two profiles holds two timers.
- Lights of this profile: one choice at the top (like every profile, one color, its own effect).
- "Connecting to your deck..." for the first seconds after HubDeck starts, instead of "No
  MasterHUB found".

## 0.1.1

- Updates reach you: HubDeck looks for a new version at start and every 6 hours while it runs,
  shows it in the window when you open it (with What's new and Install and restart), and puts
  "Update to HubDeck x.y.z..." at the top of the tray menu. In 0.1.0 the notice could be missed;
  Settings > Updates > Check now always works.
- Mochi, the dial pet, shows what it wants and which gesture gives it.

## 0.1.0 (preview)

The first public version.

- Every MasterHUB module: 15 keys, the dial with its round screen, knobs, faders, rollers and the
  base with its edge light; modules found and placed as they sit on the base, while it runs.
- Profiles that switch with the app in front, key pages, press / hold / double press, multi-actions,
  modes, toggles; a home profile you pick; sharing and import of the official app's profiles.
- Actions: apps, files, websites, hotkeys, text, scrolling, volumes, media with cover art,
  monitor brightness, system monitor, clock and timer, sounds; OBS, Streamlabs, Spotify, Home
  Assistant, MIDI, Claude Code sessions; your own apps through a small HTTP contract.
- Plugins made for Stream Deck run in HubDeck (keys as a 5x3 keypad, the dial and knobs as dials,
  their settings pages in the panel on the right); a catalog of about 200 open-source plugins to install
  with one click (Settings > Plugins).
- A tour that needs no AI: one question about what you do most, then a deck made at once for
  your modules and your apps, shown on the hardware and walked through part by part (the control
  to try blinks on the deck), each part kept or left out; nothing of yours changes until you keep it.
  If you let HubDeck count presses, the next day it names a control you never used, to swap it.
- The deck assistant (Claude Code on your account) that sketches whole decks for you, and a
  step-by-step mode with a gallery of options to try on the deck.
- Lights: one style for the whole deck with reactions (calls, microphone, agents waiting).
- The window, rebuilt around what you want a control to do: pick a key, then "What should it do?"
  with ideas from other deck owners, or drag an action onto a key; names as in the most popular
  decks (Open, Multimedia, Text, Multi action, Pages); a new page gets Previous and Next page
  keys and the page before it a Next page key, and a page nothing opens says so. The window
  shows what the hardware shows (live values, covers, clocks).
- A pressed key shows a short frame; a key whose last press failed shows a red corner until a
  press works. Fields that name an app, scene, source, device or entity are lists, not typing.
- Settings > Updates: go back to the version before. Settings > Plugins: stop and start a plugin by
  hand; a plugin over 20 % CPU says so.
- A guard hands the deck back and starts HubDeck again if it ever stops, and the window shows a
  crash report; one HubDeck at a time drives the deck.
- Reduce motion (Settings > General, taken from your system the first time): nothing blinks or
  flashes on the deck or in the window.
- Windows 10/11 and macOS (Apple silicon and Intel). On macOS: calls, profiles for apps, CPU and
  GPU temperatures, the built-in screen's brightness, and each app's own volume (macOS 14.2 or
  later; it asks once for System Audio Recording).

Measured on the release build before publishing (Windows 10, the busiest deck: 22 animations and
Mochi): 9.4 % of one CPU core on average, memory 59 -> 62 MB over 5 minutes, keys 16 pictures a
second; 3 restarts with every module back in 6 s; at rest in the tray about 3 % and 40 MB; the
window 162 frames a second with no slow frames. Installer 9.0 MB, installed 21.2 MB; cargo audit
and pnpm audit clean.

Known issues:

- macOS: this version's window was last checked on a Mac before its rebuild (2026-10-15); the
  macOS build is made and signed by CI but not yet tried on hardware. Please report what you see.
- The window shows the deck's animations (GIFs, the screensaver) at about 8 frames a second; the
  deck itself plays them at 15 or more. With the window open WebView2 uses about 300-350 MB; closed,
  HubDeck takes about 70 MB.

- macOS: after the app restarts, the keys or the dial module sometimes stops taking pictures;
  HubDeck tries to restart it by itself, and taking it off the base and putting it back always helps.
- macOS: the app is not notarised; the first time, allow it in System Settings > Privacy & Security >
  Open Anyway (see the README).
  Windows: the installer is not code-signed, so SmartScreen asks once (More info > Run anyway).
- Elgato Marketplace plugins with copy protection do not run; plugins from their authors' own pages do.
- macOS 12 to 14.1: one app's own volume cannot be set (the system and the player can).
- Linux is not supported (a Dependabot alert about `glib` concerns only the Linux build).
