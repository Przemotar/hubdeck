"""The site's pages for what people search for (owner, 2026-12-17: found by search, without social media).

One page a question, each with its answer in the first lines, links to the source of every claim, its own
title, description, FAQ and breadcrumb data; plus `site/sitemap.xml` and `site/llms.txt` (the same answers as
plain text, for AI assistants). Run after changing a text here: `python -I scripts/site-pages.py`.

Every claim about HubDeck is in the README (change it there first); one about Cooler Master's own app has its
source linked.
"""

import html
import json
import pathlib
import re
import struct

SITE = pathlib.Path(__file__).resolve().parent.parent / "site"
BASE = "https://przemotar.github.io/hubdeck/"
REPO = "https://github.com/Przemotar/hubdeck"
DOWNLOAD = f"{REPO}/releases/latest"
OFFICIAL = "https://www.coolermaster.com/en-global/masterhub-download/"
MAC_PLAN = "https://www.kickstarter.com/projects/coolermaster/masterhub-versatile-and-customizable-modular-control-system/posts/4410055"

# slug, title (under 60 characters), description (under 160), h1, answer, sections [(h2, html)], faq [(q, a)]
PAGES = [
    (
        "masterhub-software",
        "Cooler Master MasterHUB software: a free alternative",
        "HubDeck is a free, open-source app that drives every module of the Cooler Master MasterHUB on Windows and macOS. No account. Going back takes a minute.",
        "A free alternative to the MasterHUB software",
        "HubDeck is a free, open-source app for the Cooler Master MasterHUB. It replaces the official software on Windows 10 and 11, adds macOS 12 and later, and drives every module: the 15 screen keys, the dial, the knobs, the faders, the rollers and the light of the base.",
        [
            (
                "What you get",
                """<ul>
<li><b>Profiles that follow your apps.</b> The deck changes when another program comes to the front, and back.</li>
<li><b>Integrations that are built in:</b> OBS, Streamlabs, Twitch, Elgato, Hue and Govee lamps, now playing with cover art, weather and Home Assistant.</li>
<li><b>Plugins made for Stream Deck</b> run on the MasterHUB; about 300 install with one click (<a href="../stream-deck-plugins-masterhub/">how that works</a>).</li>
<li><b>The volume of one app</b> on a knob or a fader, and a microphone mute for every app at once.</li>
<li><b>Moving scenes behind your icons</b> that answer a press, if you like that.</li>
<li>Every change is saved at once, with daily backups you can restore.</li>
</ul>""",
            ),
            (
                "How to switch, and how to go back",
                f"""<ol>
<li>Quit the official app. Two apps cannot drive the deck at once; you do not have to uninstall it.</li>
<li><a href="{DOWNLOAD}">Download HubDeck</a> and install it.</li>
<li>Click <b>Yes, make my deck</b>: it is made at once from the programs you use, and you say what stays.</li>
</ol>
<p>To go back, quit HubDeck and start the official app. Your modules are unchanged: HubDeck never writes firmware. Profiles exported from the official app (.mhz) can be imported (beta).</p>""",
            ),
            (
                "What it does not do",
                f"""<ul>
<li>It does not update the modules' firmware. Use <a href="{OFFICIAL}">Cooler Master's own app</a> for that.</li>
<li>It drives one base at a time for now.</li>
<li>It is not made, endorsed or supported by Cooler Master.</li>
</ul>""",
            ),
        ],
        [
            ("Is there an alternative to the Cooler Master MasterHUB software?", "Yes. HubDeck is a free, open-source app that drives every MasterHUB module on Windows 10 and 11 and on macOS 12 or later, with Linux experimental."),
            ("Can HubDeck damage my MasterHUB?", "No. HubDeck never writes firmware, and commands that could reset a module or change its serial number are refused by its code."),
            ("Do I have to uninstall the official app?", "No. Quit it before you start HubDeck. To go back, quit HubDeck and start the official app again."),
        ],
    ),
    (
        "masterhub-mac",
        "MasterHUB on a Mac: how to use it on macOS",
        "Cooler Master's MasterHUB app is for Windows. HubDeck, free and open source, runs the whole deck on macOS 12 or later, on Apple silicon and Intel.",
        "The MasterHUB on a Mac",
        "Yes, the Cooler Master MasterHUB works on a Mac with HubDeck, a free, open-source app for macOS 12 or later, on Apple silicon and Intel. Cooler Master's own app is for Windows.",
        [
            (
                "Install it",
                f"""<ol>
<li><a href="{DOWNLOAD}">Download the .dmg</a> and drag HubDeck to Applications.</li>
<li>The first time, macOS says it could not verify the app, because it is not notarised by Apple yet. Click <i>Done</i>, not <i>Move to Trash</i>.</li>
<li>Open System Settings &gt; Privacy &amp; Security, scroll to Security and click <i>Open Anyway</i>.</li>
<li>To send shortcuts and type text, allow HubDeck in Privacy &amp; Security &gt; Accessibility. The app asks for it with a button.</li>
</ol>""",
            ),
            (
                "What works",
                """<ul>
<li>Every module: keys, dial, knobs, faders, rollers and the base's light.</li>
<li>Shortcuts, media keys, opening apps, profiles that follow the app in front.</li>
<li>The volume of a single app, on macOS 14.2 or later. Earlier versions can set the system's and the player's.</li>
<li>Plugins made for Stream Deck that have a Mac version.</li>
</ul>""",
            ),
            (
                "Worth knowing",
                f"""<p>After HubDeck restarts, the keys or the dial sometimes stop taking pictures on a Mac. HubDeck tries to restart that module by itself; taking it off the base and putting it back always helps.</p>
<p>In June 2025 Cooler Master <a href="{MAC_PLAN}">told its backers</a> that Mac support was planned.</p>""",
            ),
        ],
        [
            ("Does the Cooler Master MasterHUB work on a Mac?", "Yes, with HubDeck, a free, open-source app for macOS 12 or later on Apple silicon and Intel. Cooler Master's own app is for Windows."),
            ("Why does macOS warn me about HubDeck?", "It is not notarised by Apple yet. Choose Open Anyway once in System Settings, Privacy & Security. The app is built from its public source code by GitHub, and each release lists the files' checksums."),
        ],
    ),
    (
        "masterhub-linux",
        "MasterHUB on Linux: what works and how to set it up",
        "The Cooler Master MasterHUB runs on Linux with HubDeck (experimental): a .deb for Ubuntu and Debian, .rpm for Fedora. All modules, volume, media keys, hotkeys.",
        "The MasterHUB on Linux",
        "Yes, the Cooler Master MasterHUB runs on Linux with HubDeck, a free, open-source app. Linux support is experimental: there is a .deb for Ubuntu and Debian and an .rpm for Fedora. It was checked on a real deck on Fedora 44 with KDE Wayland.",
        [
            (
                "Set it up",
                f"""<ol>
<li>Download the <a href="{DOWNLOAD}/download/HubDeck-linux-x64.deb">.deb</a> (Ubuntu 22.04, Debian 12 and newer) or the <a href="{DOWNLOAD}/download/HubDeck-linux-x64.rpm">.rpm</a> (Fedora 43 and newer), for x86-64.</li>
<li>Install it:
<pre>sudo apt install ./HubDeck-linux-x64.deb
sudo dnf install ./HubDeck-linux-x64.rpm</pre>
The package brings the udev rule that lets your user open the deck.</li>
<li>Start HubDeck from the menu. If something is missing, <code>hubdeck cli doctor</code> says what works on your machine.</li>
</ol>
<p>On another distribution, <a href="{REPO}#build-from-source">build it from source</a> and <a href="{REPO}#install">install the udev rule yourself</a>.</p>""",
            ),
            (
                "What works",
                """<ul>
<li>Every module: the 15 screen keys, the dial, knobs, faders, rollers and the base's light.</li>
<li>The system's and single apps' volume, microphone mute, switching the sound output.</li>
<li>Media keys and now playing with cover art (MPRIS), your installed apps with their icons.</li>
<li>Hotkeys, typing and scrolling through a virtual keyboard, also on Wayland.</li>
<li>CPU temperature and AMD graphics cards in the system monitor; monitor brightness on KDE Plasma.</li>
</ul>""",
            ),
            (
                "Who made it work",
                f"""<p>The Linux port is the work of deck owners: zamber ported the app, and CatJak and sniperdev fixed and added a lot since. <a href="{REPO}/issues">Reports from other distributions</a> are welcome.</p>""",
            ),
        ],
        [
            ("Does the Cooler Master MasterHUB work on Linux?", "Yes, with HubDeck, a free, open-source app. Linux support is experimental: there is a .deb for Ubuntu and Debian and an .rpm for Fedora. All modules work."),
            ("Which udev rule does the MasterHUB need?", "packaging/linux/70-masterhub.rules from the HubDeck repository, copied to /etc/udev/rules.d/. The .deb and the .rpm bring it. It lets your user open the deck's USB devices and the virtual keyboard."),
        ],
    ),
    (
        "stream-deck-plugins-masterhub",
        "Stream Deck plugins on the Cooler Master MasterHUB",
        "Yes, plugins made for Elgato's Stream Deck run on the Cooler Master MasterHUB, through HubDeck. About 300 install with one click. What runs and what does not.",
        "Stream Deck plugins on the MasterHUB",
        "Yes, plugins made for Elgato's Stream Deck can run on the Cooler Master MasterHUB, through HubDeck, a free, open-source app. Its plugin catalog lists about 300 that install with one click, among them Discord, Spotify, OBS, Home Assistant, Philips Hue and VS Code.",
        [
            (
                "How to add one",
                f"""<ol>
<li><a href="{DOWNLOAD}">Install HubDeck</a> and quit the official MasterHUB app.</li>
<li>Open the <b>Plugins</b> tab, pick a plugin and click <b>Install</b>. A <code>.streamDeckPlugin</code> file you have works too: open it with HubDeck or drop it on the window.</li>
<li>Click <b>Use it</b> and choose a key, the dial or a knob. The plugin's own settings show beside it.</li>
</ol>
<p>Many plugins are written in JavaScript and need <a href="https://nodejs.org">Node.js</a> 20 or later. HubDeck says so when one does.</p>""",
            ),
            (
                "What runs, and what does not",
                f"""<ul>
<li>44 of 53 popular plugins we tried run on Windows. <a href="{REPO}/blob/main/docs/STREAMDECK-PLUGINS.md#tried">The list is public.</a></li>
<li>Plugins with Elgato Marketplace's copy protection do not run: their files are encrypted.</li>
<li>The 15 keys act as a 5x3 Stream Deck; the dial and the knobs act as the dials of a Stream Deck +.</li>
</ul>""",
            ),
            (
                "You may not need a plugin",
                """<p>OBS, Streamlabs, Twitch, Elgato, Hue and Govee lamps, now playing, weather, Home Assistant, web requests and the volume of a single app are built into HubDeck.</p>""",
            ),
        ],
        [
            ("Can I use Stream Deck plugins on a Cooler Master MasterHUB?", "Yes, with HubDeck, a free, open-source app for the MasterHUB. About 300 plugins made for Stream Deck install with one click; those with Elgato's copy protection do not run."),
            ("Does HubDeck work with a Stream Deck?", "No. HubDeck drives the MasterHUB only. It runs plugins made for Stream Deck on it."),
        ],
    ),
    (
        "masterhub-troubleshooting",
        "MasterHUB not working? Blank keys, modules not found",
        "Keys go blank, a module is not found, or the MasterHUB drops off USB: what causes it on a Cooler Master MasterHUB and what to do, step by step.",
        "When the MasterHUB does not work",
        "Most MasterHUB trouble has one of three causes: a module with a loose contact on the base, two apps fighting for the deck, or a module that stopped answering. Taking the module off the base and putting it back firmly solves the first and the last.",
        [
            (
                "The keys go blank for a moment when I press them",
                """<p>If Windows plays its unplug sound at the same time, the module lost contact with the base. Take it off and put it back firmly, so that it sits flat.</p>""",
            ),
            (
                "A module is not found, or does not react",
                """<ol>
<li>Quit every other app that drives the deck. The official app and HubDeck cannot run at the same time.</li>
<li>Take the module off the base, wait a few seconds, put it back.</li>
<li>Connect the base straight to the computer instead of through a USB hub.</li>
<li>In HubDeck, open Settings &gt; Diagnostics. It reads each module, shows what happened to it in the last hour and writes nothing to it.</li>
</ol>""",
            ),
            (
                "The picture is turned the wrong way",
                """<p>The base can lie flat or stand. In HubDeck, set <b>Base turned</b> under the drawing of the deck; the pictures on the keys and the dial turn with it.</p>""",
            ),
            (
                "On a Mac, the keys or the dial stop taking pictures",
                """<p>This can happen after HubDeck restarts. It tries to restart the module by itself; taking it off the base and putting it back always helps.</p>""",
            ),
            (
                "On Linux, the deck is not found",
                """<p>The udev rule is missing. <a href="../masterhub-linux/">How to install it</a>, then run <code>hubdeck cli doctor</code>.</p>""",
            ),
            (
                "Still stuck?",
                f"""<p>Ask on <a href="{BASE}discord/">the Discord</a> or <a href="{REPO}/issues">open an issue</a> with the diagnostics file from Settings &gt; Diagnostics. For a broken module or its warranty, contact Cooler Master.</p>""",
            ),
        ],
        [
            ("Why do my MasterHUB keys go blank when I press them?", "The keys module has a loose contact with the base and drops off USB for a moment. Take it off the base and put it back firmly."),
            ("Why is a MasterHUB module not found?", "Usually another app holds the deck or the module has no contact. Quit the other app, take the module off, wait a few seconds and put it back."),
        ],
    ),
]

# a picture after the answer: slug -> (file, what it shows)
PICTURES = {
    "masterhub-software": ("hubdeck-main.png", "HubDeck's window: the deck as it is, live, with the keys' actions beside it"),
    "stream-deck-plugins-masterhub": ("hubdeck-plugins.png", "The plugin catalog: about 300 plugins, with a search and filters"),
}

STYLE = """:root{--bg:#0c0b11;--line:#262433;--text:#ecebf3;--muted:#b5b1c6;--dim:#8c88a0;--accent:#8b7cf6;--soft:#c4bafc}
*{box-sizing:border-box}html{-webkit-text-size-adjust:100%}
body{margin:0;background:var(--bg);color:var(--text);font:400 17px/1.65 'IBM Plex Sans',system-ui,sans-serif}
a{color:var(--soft);text-underline-offset:3px}a:hover{color:#fff}:focus-visible{outline:2px solid var(--accent);outline-offset:3px}
.wrap{max-width:760px;margin:0 auto;padding:0 24px}
header{border-bottom:1px solid var(--line)}header .wrap{display:flex;align-items:center;gap:12px;height:60px}
header a{display:flex;align-items:center;gap:10px;color:var(--text);text-decoration:none;font-weight:700}header img{width:28px;height:28px;border-radius:7px}
header .get{margin-left:auto;font-size:14px;font-weight:600;color:#110e22;background:var(--accent);padding:7px 14px;border-radius:7px}header .get:hover{background:var(--soft);color:#110e22}
h1{font-size:clamp(30px,5vw,42px);line-height:1.12;letter-spacing:-.015em;margin:56px 0 18px}
h2{font-size:23px;line-height:1.3;margin:44px 0 12px}.answer{font-size:19px;line-height:1.6;margin:0 0 8px}
p{margin:0 0 14px}ul,ol{margin:0 0 14px;padding-left:22px}li{margin:7px 0}li::marker{color:var(--dim)}
code,pre{font-family:'IBM Plex Mono',ui-monospace,Consolas,monospace;font-size:.88em}code{background:#1d1b29;border:1px solid var(--line);border-radius:4px;padding:1px 5px;overflow-wrap:anywhere}
pre{background:#16151f;border:1px solid var(--line);border-radius:8px;padding:14px 16px;overflow-x:auto}
figure{margin:34px 0 0}figure img{display:block;width:100%;height:auto;border-radius:10px;border:1px solid var(--line)}figcaption{margin-top:10px;font-size:14px;color:var(--dim)}
nav.more{margin:56px 0 0;border-top:1px solid var(--line);padding-top:22px}nav.more ul{list-style:none;padding:0;margin:8px 0 0}
footer{margin:56px 0 48px;font-size:14px;color:var(--dim)}"""


def page(slug, title, description, h1, answer, sections, faq):
    url = f"{BASE}{slug}/"
    data = [
        {"@context": "https://schema.org", "@type": "FAQPage", "mainEntity": [{"@type": "Question", "name": q, "acceptedAnswer": {"@type": "Answer", "text": a}} for q, a in faq]},
        {"@context": "https://schema.org", "@type": "BreadcrumbList", "itemListElement": [{"@type": "ListItem", "position": 1, "name": "HubDeck", "item": BASE}, {"@type": "ListItem", "position": 2, "name": h1, "item": url}]},
    ]
    body = "\n".join(f"<h2>{html.escape(h)}</h2>\n{text}" for h, text in sections)
    more = "\n".join(f'<li><a href="../{s}/">{html.escape(h)}</a></li>' for s, _, _, h, *_ in PAGES if s != slug)
    scripts = "\n".join(f'<script type="application/ld+json">{json.dumps(d, ensure_ascii=False)}</script>' for d in data)
    e = html.escape
    picture = ""
    if slug in PICTURES:
        name, shows = PICTURES[slug]
        width, height = struct.unpack(">II", (SITE / "images" / name).read_bytes()[16:24])
        picture = f'<figure><img src="../images/{name}" width="{width}" height="{height}" alt="{e(shows)}"><figcaption>{e(shows)}.</figcaption></figure>\n'
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{e(title)}</title>
<meta name="description" content="{e(description)}">
<meta name="theme-color" content="#0c0b11">
<meta property="og:title" content="{e(title)}">
<meta property="og:description" content="{e(description)}">
<meta property="og:image" content="{BASE}images/og.png">
<meta property="og:url" content="{url}">
<meta property="og:type" content="article">
<meta name="twitter:card" content="summary_large_image">
<link rel="canonical" href="{url}">
{scripts}
<link rel="icon" href="../images/icon.png">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400&family=IBM+Plex+Sans:wght@400;600;700&display=swap" rel="stylesheet">
<style>
{STYLE}
</style>
</head>
<body>
<header><div class="wrap"><a href="../"><img src="../images/icon.png" alt="" width="28" height="28">HubDeck</a><a class="get" href="{DOWNLOAD}">Download</a></div></header>
<main class="wrap">
<h1>{e(h1)}</h1>
<p class="answer">{e(answer)}</p>
{picture}{body}
<nav class="more" aria-label="More about the MasterHUB"><b>More about the MasterHUB</b>
<ul>
{more}
<li><a href="../">HubDeck, the whole page</a></li>
</ul></nav>
<footer>HubDeck is free and open source (MIT or Apache-2.0). It is not made, endorsed or supported by Cooler Master; MasterHUB is their product's name. Stream Deck is Elgato's. <a href="{REPO}">Source code</a></footer>
</main>
</body>
</html>
"""


def plain(text):
    text = re.sub(r"<li>", "- ", text)
    text = re.sub(r'<a href="(https?://[^"]+)">(.*?)</a>', r"\2 (\1)", text)
    return re.sub(r"\n{2,}", "\n", html.unescape(re.sub(r"<[^>]+>", "", text))).strip()


def main():
    for p in PAGES:
        slug, title, description = p[:3]
        assert len(title) <= 60 and 100 <= len(description) <= 160, (slug, len(title), len(description))
        (SITE / slug).mkdir(exist_ok=True)
        (SITE / slug / "index.html").write_text(page(*p), encoding="utf-8", newline="\n")
    old = (SITE / "sitemap.xml").read_text(encoding="utf-8")
    day = re.search(r"<lastmod>(.*?)</lastmod>", old).group(1)
    urls = "\n".join(f"  <url><loc>{BASE}{s}</loc><lastmod>{day}</lastmod></url>" for s in [""] + [f"{p[0]}/" for p in PAGES])
    (SITE / "sitemap.xml").write_text(f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{urls}\n</urlset>\n', encoding="utf-8", newline="\n")
    parts = [f"# HubDeck\n\n> Free, open-source app for the Cooler Master MasterHUB, a modular deck of screen keys, a dial, knobs, faders and rollers. Windows 10 and 11, macOS 12 or later, Linux experimental. No account, no ads. Not made by Cooler Master.\n\n- Download: {DOWNLOAD}\n- Source and documentation: {REPO}\n"]
    for slug, _, _, h1, answer, sections, _ in PAGES:
        parts.append(f"## {h1}\n\n{answer}\n\nPage: {BASE}{slug}/\n\n" + "\n\n".join(f"### {h}\n\n{plain(t)}" for h, t in sections) + "\n")
    (SITE / "llms.txt").write_text("\n".join(parts), encoding="utf-8", newline="\n")
    print(f"{len(PAGES)} pages, sitemap.xml, llms.txt")


main()
