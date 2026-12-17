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
| Stream Deck plugins | whatever each plugin does; they are separate programs |
| The deck assistant | your messages, and with your OK a list of the apps you used most, go to Anthropic through your own Claude Code; nothing is sent until you start a talk |
| Report a problem | a GitHub issue form opens in your browser; you choose what to send |
| Help improve HubDeck (off until you say yes) | once a week, a short report to the maker's own server; see below |
| Send a crash report (only with your click) | the text the window shows you, with HubDeck's version, your system's version and the place in the code; kept for 90 days |

## Help improve HubDeck

After a few days HubDeck asks once whether it may send a weekly report. Until you say yes, nothing is
counted for it and nothing is sent. The window shows the very report, word for word, before you decide
and at any time later (Settings > Help).

**What is in it**: HubDeck's version, your system and its version, the window's language, how many modules of
each kind and how many profiles you have; which of HubDeck's own presets, screensavers, options and actions
you use, how often and for how long; how often something failed, and where in HubDeck's code; and a random
number made when you say yes, so that one computer is counted once.

**What is never in it**: your texts and labels, names of profiles, apps or files, addresses, passwords,
serial numbers, what you typed or played.

**Where it goes**: a server of the maker's at Cloudflare, with its database in the European Union. Your IP
address is used for a moment to limit how many requests one sender can make, and is not stored with the report. Reports are kept for 13 months.

**Changing your mind**: switch it off in Settings > Help and HubDeck forgets its counts and has the server
delete what this computer sent. The code of both sides is in this repository
(`app/src-tauri/src/engine/insights.rs`, `server/insights/`).

## What stays on your computer

Counting which keys you press (for the assistant, and for the next day's "you never used this
knob" card after the tour) is off until you switch it on, stays on your computer, and switching it
off forgets it. The tour looks at your modules and the apps you use on this computer only; its
sound for the volume part is a file inside HubDeck. On macOS, setting one app's own volume routes
that app's sound through HubDeck to play it at the level you set (the system calls it System Audio
Recording): nothing is recorded or saved, and the app plays straight again when HubDeck quits. Spectrum and lights to the music read the sound your computer plays (Windows: loopback capture of the speakers; macOS 14.2 or newer: a Core Audio tap, which macOS asks you to allow once as System Audio Recording; no microphone), only while one of them is on; nothing is recorded, saved or sent. Claude Code sessions on keys send only their state, the
project folder's name and the tool's name to HubDeck, never your prompts.
