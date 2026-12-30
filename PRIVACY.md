# Privacy

HubDeck has no account and no cloud, and it sends nothing about how you use it unless you say yes.
Everything it keeps stays on your computer, in its data folder (`%APPDATA%\dev.hubdeck.app` on Windows, `~/Library/Application Support/dev.hubdeck.app`
on macOS).

What leaves your computer, and only when you use the feature:

| Feature | What is sent, and where |
|---|---|
| Checking for updates (on by default, Settings > Updates) | a request for the newest release to GitHub |
| Now playing with cover art | the cover picture, from the address the music player gives (Spotify's or Apple's servers) |
| The "Discover HubDeck" sample profile | its Live page shows the Bitcoin price from api.coingecko.com while that page is on the deck; delete the profile or that key to stop it |
| Shared profiles gallery | a download of the gallery list from GitHub |
| Plugin catalog (Settings > Plugins) | the catalog list from openactionapi.github.io and its icons; on Install, the plugin file from its author's GitHub |
| Weather, calendar, live values | requests to the addresses you set (Open-Meteo for weather) |
| OBS, Home Assistant, Streamlabs, Spotify, Twitch | requests to those apps or services, with the access you gave them |
| Lamps (Elgato, Philips Hue, Govee) | only to the lamps and the Hue bridge on your own network: a question who is there when you open the list of lamps, then their brightness and color; the Hue bridge's key is kept in your system's credential store |
| Stream Deck plugins | whatever each plugin does; they are separate programs |
| The deck assistant | your messages, and with your OK a list of the apps you used most, go to Anthropic through your own Claude Code; nothing is sent until you start a talk |
| Report on GitHub | an issue form opens in your browser; you choose what to send |
| Help improve HubDeck (off until you say yes) | once a day, a short report to the maker's own server; see below |
| Send a crash report (only with your click) | the text the window shows you, with HubDeck's version, your system's version, the place in the code, how long it had run and its exit code; kept for 90 days |
| Write to the author (only with your click) | what you wrote, the e-mail or name if you gave one, HubDeck's version and your system's version, to the maker's own server; with a problem also your modules and the last errors, without paths, addresses and serial numbers: the window shows them, and a tick leaves them out; kept for a year, then deleted |
| Buy me a coffee (only with your click) | your browser opens an address of the maker's, which leads on to Ko-fi and adds one to a count for the day and the button pressed (since 1.1.1: which of the four); nothing about you, your computer or HubDeck is sent with it or kept |

## Help improve HubDeck

The day after your first start, once your deck is set up, HubDeck asks once whether it may send a daily report. Until you say yes, nothing is
counted for it and nothing is sent; only how far that first start went is remembered on your computer. The question says in short what is sent and what never is, and one press away is
the very report, word for word, before you decide and at any time later (Settings > Help).

**What is in it**: HubDeck's version, your system and its version, the window's language, how many modules of
each kind (hubs, too; the most at once that day) and how many profiles you have; which of HubDeck's own presets, screensavers, options and actions
you use, how often and for how long; how long each action is to be seen on the keys and the dial, and which
places of HubDeck's window you open and how often; which of its windows and cards come up, in the window and on the dial, and what
you press in them, that you picked, named or let go of one of several hubs (never the name), that one shows the first one's profile or has lights and looks of its own, that a profile was copied to it or its scene had to go slower, that a search found nothing or led to a plugin (never the words), how far your first start and the setup of Twitch went (these since 1.1.0; whoever said
yes before is asked once); which programs of a closed list of about 60 well-known ones (Spotify,
Discord, OBS, Photoshop…) have a key, a knob or a profile, any other only as a number of "others"; whether your layout is as made
at the start, made with the assistant or set by hand (these four since 0.3.0; whoever said yes before is asked once, and
until then none of them is in the report, which stays weekly); how often something failed, and where in HubDeck's code; what failed and how: which kind of module did not take a picture or
a light, why a plugin did not start (never which one), how HubDeck ended, each with your system's error number (since 1.1.0; not from
those who were asked whether the report may say more and kept it as it was); and a random
number made when you say yes, so that one computer is counted once.

**What is never in it**: your texts and labels, names of profiles, of files and of programs outside that list, addresses, passwords,
serial numbers, what you typed or played.

**Where it goes**: a server of the maker's at Cloudflare, with its database in the European Union. Your IP
address is used for a moment to limit how many requests one sender can make, and is not stored with the report. Reports are kept for 13 months.

**Changing your mind**: switch it off in Settings > Help and HubDeck forgets its counts and has the server
delete what this computer sent. The code of both sides is in this repository
(`app/src-tauri/src/engine/insights.rs`, `server/insights/`).

## What stays on your computer

The key that lights up because you mostly press it next (Look > Motion) is learnt by counting: names of programs and places of
keys with a number each, in `next.json`; a button there forgets it. What you copied, the live pictures of windows and the keys you
recorded for the Crank are in memory only, and gone when you close them or HubDeck.

With more than one hub, `settings.json` keeps each one's serial number, the USB port it was last on, the name you gave it, and which profile and looks of its own it has. A profile says which hub it is for by a short code made from that number, never the number itself, and one you export says nothing of it.

Counting which keys you press (for the assistant, and for the next day's "you never used this
knob" card after the tour) is off until you switch it on, stays on your computer, and switching it
off forgets it. The tour looks at your modules and the apps you use on this computer only; its
sound for the volume part is a file inside HubDeck. On macOS, setting one app's own volume routes
that app's sound through HubDeck to play it at the level you set (the system calls it System Audio
Recording): nothing is recorded or saved, and the app plays straight again when HubDeck quits. Spectrum and lights to the music read the sound your computer plays (Windows: loopback capture of the speakers; macOS 14.2 or newer: a Core Audio tap, which macOS asks you to allow once as System Audio Recording; no microphone), only while one of them is on; nothing is recorded, saved or sent. Claude Code sessions on keys send only their state, the
project folder's name and the tool's name to HubDeck, never your prompts.
