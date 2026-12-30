import type { ActionDef } from "./engine";
import type { Found } from "./find";
import { getLanguage } from "./i18n";

/**
 * Other words people search an action with, in English, Polish and Japanese: the names HubDeck used before, the ones other
 * decks and their most downloaded plugins use ("volume mixer", "window mover", "world clock"). Read by the window's search
 * and by the action list alike (2026-12-29: both found nothing for things HubDeck has).
 */
export const ALSO_CALLED: Record<string, string> = {
  "core.launch": "open app file website url application program launcher shortcut otwórz aplikację plik lub stronę skrót uruchom 起動 アプリ ファイル ウェブサイト",
  "core.game": "steam epic gog launcher library gra biblioteka ゲーム",
  "core.hotkey": "keyboard shortcut key combination keystroke keybind skrót klawiszowy klawiatura kombinacja ショートカット キーボード",
  "core.media": "media control play pause next previous track music sterowanie multimediami muzyka utwór pauza 再生 一時停止 音楽",
  "core.volume": "sound level mute louder quieter głośniej ciszej wycisz dźwięk ミュート 音 音量",
  "core.seek": "rewind forward skip vlc youtube netflix przewiń film 早送り 巻き戻し",
  "core.mic": "mute microphone mic push to talk wycisz mikrofon ミュート マイク",
  "core.audioDevice": "switch output input speakers headphones headset audio switcher przełącz głośniki słuchawki urządzenie スピーカー ヘッドホン 切り替え",
  "core.nowPlaying": "song cover album art spotify apple music youtube music okładka piosenka co gra 曲 ジャケット",
  "core.monitor": "hardware pc computer stats performance vitals task manager cpu gpu ram fps monitor komputera sprzętu obciążenie wydajność パソコン 負荷",
  "core.brightness": "display screen ddc dim darker jasność monitora ekranu ciemniej 画面 明るさ",
  "core.monitorInput": "kvm hdmi displayport switch source wejście przełącz ekran 入力 切り替え",
  "core.live": "api json sensor website number counter stock price crypto calendar weather kurs cena czujnik kalendarz pogoda 株価 センサー カレンダー",
  "core.http": "api webhook rest curl post get",
  "core.arrange": "window mover snap resize move windows layout tile fancyzones przesuń okno układ okien przyciągnij ウィンドウ 移動 配置",
  "core.desk": "virtual desktop workspace windows group pulpit wirtualny デスクトップ",
  "core.windowTo": "window mover snap resize move half third fancyzones tile przesuń okno połowa ekranu ウィンドウ 移動 半分",
  "core.counter": "count death deaths tally number score plus minus licz śmierci punkty wynik 数える デス数",
  "core.clip": "instant replay shadowplay nvidia medal highlight record game bar powtórka klip nagraj ostatnie リプレイ 録画",
  "core.camera": "webcam camera hub zoom focus brightness exposure white balance logitech elgato facecam kamerka kamera przybliżenie ostrość ウェブカメラ ズーム",
  "core.lamp": "light lamp hue philips elgato key light govee bulb strip ring brightness dimmer room smart home światło lampa żarówka pokój ściemniacz 照明 ライト 電球",
  "core.windows": "switcher alt tab task open programs przełącz okna otwarte programy ウィンドウ 一覧",
  "core.clipboard": "copy paste history schowek kopiuj wklej historia クリップボード 履歴",
  "core.text": "type text snippet phrase template wpisz tekst szablon テキスト 入力",
  "core.multi": "multi-action macro sequence two things actions at once both several together sekwencja akcji makro dwie dwa kilka rzeczy naraz razem マクロ",
  "core.toggle": "toggle hotkey switch on off przełącznik 切り替え",
  "core.sound": "play sound soundboard effect odtwórz dźwięk efekt サウンドボード 効果音",
  "core.page": "folder page strona フォルダー",
  "core.nextPage": "page folder strona",
  "core.previousPage": "page folder back strona wstecz",
  "core.clock": "time date hour watch world time zone godzina data zegarek strefa czasowa 時計 時刻",
  "core.timer": "countdown alarm egg minutnik odliczanie タイマー",
  "core.pomodoro": "focus break work skupienie przerwa ポモドーロ 集中",
  "core.run": "powershell batch script terminal cmd skrypt polecenie スクリプト コマンド",
  "core.lighting": "led rgb color diody kolor",
  "ha.brightness": "lamp light dimmer smart home lampa światło ściemniacz 照明",
  "ha.toggle": "lamp light plug smart home lampa światło gniazdko 照明",
  "obs.replay": "clip instant replay powtórka klip クリップ",
  "midi.cc": "daw controller ableton fl studio",
};

/** One thing an action does, with its choices already made: what people look for by its own name ("weather" is a Live value). */
export interface Ready {
  id: string;
  action: string;
  params: Record<string, unknown>;
  name: Record<"en" | "pl" | "ja", string>;
  words: string;
  icon?: string;
  /** It is a press: not for a fader. */
  press?: boolean;
}
export const READY: Ready[] = [
  { id: "appVolume", action: "core.volume", params: { target: "app" }, name: { en: "One app's volume", pl: "Głośność programu", ja: "アプリの音量" }, words: "volume mixer controller application program per-app audio mixer mikser głośności dźwięku aplikacji 音量ミキサー ミキサー" },
  { id: "speakerMute", action: "core.volume", params: { target: "system" }, name: { en: "Mute speakers", pl: "Wycisz głośniki", ja: "スピーカーをミュート" }, words: "speaker mute sound off audio mute headphones silence wyciszenie głośnika dźwięk cisza スピーカー ミュート 消音", icon: "volume-off", press: true },
  { id: "cpuTemp", action: "core.monitor", params: { metric: "cpuTemp" }, name: { en: "CPU temperature", pl: "Temperatura procesora", ja: "CPU温度" }, words: "cpu temp processor heat hot temperatura cpu ciepło 温度", icon: "thermometer" },
  { id: "gpuTemp", action: "core.monitor", params: { metric: "gpuTemp" }, name: { en: "GPU temperature", pl: "Temperatura karty graficznej", ja: "GPU温度" }, words: "gpu temp graphics card heat hot temperatura gpu 温度", icon: "thermometer" },
  { id: "ram", action: "core.monitor", params: { metric: "ram" }, name: { en: "Memory used", pl: "Zajęta pamięć", ja: "メモリ使用量" }, words: "ram memory usage pamięć メモリ" },
  { id: "net", action: "core.monitor", params: { metric: "net" }, name: { en: "Network traffic", pl: "Ruch w sieci", ja: "ネットワークの通信量" }, words: "network internet speed bandwidth download upload mbps sieć internet pobieranie wysyłanie transfer 通信速度" },
  { id: "disk", action: "core.monitor", params: { metric: "disk" }, name: { en: "Disk traffic", pl: "Ruch na dyskach", ja: "ディスクの読み書き" }, words: "disk drive ssd read write dysk zapis odczyt" },
  { id: "weather", action: "core.live", params: { source: "weather" }, name: { en: "Weather", pl: "Pogoda", ja: "天気" }, words: "weather forecast temperature outside rain prognoza pogody temperatura na zewnątrz deszcz 天気予報 気温", icon: "cloud-sun" },
  { id: "battery", action: "core.live", params: { source: "battery" }, name: { en: "Battery", pl: "Bateria", ja: "バッテリー" }, words: "battery level charge mouse headphones headset earbuds controller pad bluetooth bateria naładowanie mysz słuchawki 残量 充電", icon: "zap" },
  { id: "dropped", action: "core.live", params: { source: "obs" }, name: { en: "Dropped frames in OBS", pl: "Zgubione klatki w OBS", ja: "OBSのコマ落ち" }, words: "obs dropped frames stream health lag stutter network zgubione klatki transmisja przycina コマ落ち 配信", icon: "radio" },
  { id: "calendar", action: "core.live", params: { source: "calendar" }, name: { en: "Next calendar event", pl: "Najbliższe wydarzenie", ja: "次の予定" }, words: "calendar meeting appointment google outlook agenda kalendarz spotkanie カレンダー 予定", icon: "calendar" },
  { id: "worldClock", action: "core.clock", params: { zone: "America/New_York" }, name: { en: "World clock", pl: "Zegar światowy", ja: "世界時計" }, words: "world clock time zone city clocks strefa czasowa miasto zegar świat 時差 タイムゾーン", icon: "globe" },
  { id: "stopwatch", action: "core.clock", params: { press: "stopwatch" }, name: { en: "Stopwatch", pl: "Stoper", ja: "ストップウォッチ" }, words: "stopwatch stop watch lap measure time stoper zmierz czas", icon: "timer", press: true },
];
const readyId = (r: Ready) => `${r.action}#${r.id}`;
const readyName = (r: Ready, lang: string) => r.name[lang as "en"] ?? r.name.en;

/** `core.live#weather` -> that action with the weather already chosen; a plain id stays what it is. */
export function readyAction(actions: ActionDef[], id: string): ActionDef | undefined {
  const [action, ready] = id.split("#");
  const def = actions.find((a) => a.id === action);
  const r = ready ? READY.find((x) => readyId(x) === id) : undefined;
  return def && r ? { ...def, ready: true, name: readyName(r, getLanguage()), icon: r.icon ?? def.icon, params: def.params.map((p) => (p.key in r.params ? ({ ...p, default: r.params[p.key] } as typeof p) : p)) } : def;
}

/** The ready ones of the actions offered here, each with its own name (`row`: its id in a list). */
export const readyOf = (actions: ActionDef[]) =>
  READY.flatMap((r) => {
    const def = readyAction(actions, readyId(r));
    // a choice this system does not have is not offered
    const has = def && Object.entries(r.params).every(([k, v]) => def.params.some((p) => p.key === k && (p.type !== "select" || p.options.some(([o]) => o === v))));
    return has ? [{ row: readyId(r), def, words: `${Object.values(r.name).join(" ")} ${r.words}`, press: !!r.press }] : [];
  });

/**
 * Programs HubDeck has nothing of its own for, each with the one catalog plugin that was tried here and works (`tried` in
 * sdcatalog.json, checked by a test); the name is the catalog's. What no tried plugin covers (Voicemod, VoiceMeeter) is not
 * here: the search then only offers to look among the plugins, which say themselves that they were not tried.
 */
export const PLUGIN_FOR: { id: string; name: string; words: string }[] = [
  { id: "me.amankhanna.oadiscord", name: "Discord", words: "discord chat channel mute deafen głos kanał ディスコード" },
  { id: "cz.danol.discordmixer", name: "Discord Volume Mixer", words: "discord user volume person głośność osoby" },
  { id: "com.baptiewright.nanoleaf", name: "Nanoleaf Controller", words: "nanoleaf light panels panele" },
  { id: "com.chrisregado.googlemeet", name: "Google Meet", words: "meet hand camera call spotkanie" },
  { id: "fun.shiro.ytmd", name: "YouTube Music Desktop Connector", words: "youtube music ytmusic" },
  { id: "com.zergo0.teamspeak3integration", name: "TeamSpeak 3 Integration", words: "teamspeak ts3" },
  { id: "com.frostycoolslug.goxlr-utility", name: "GoXLR Utility for StreamDeck", words: "goxlr mixer" },
  { id: "dev.cazzar.streamdeck.vtubestudio", name: "VTubeStudio", words: "vtube studio vtuber live2d" },
  { id: "com.moeilijk.hwinfo", name: "HWiNFO", words: "hwinfo64 fan voltage sensors wentylator czujniki" },
  { id: "com.nicollasr.streamdeckvsc", name: "Visual Studio Code", words: "vscode vs code editor" },
  { id: "com.jetbrains.ide", name: "JetBrains IDE", words: "intellij idea pycharm webstorm rider" },
  { id: "com.victorgrycuk.colorpicker", name: "Color Picker", words: "colour eyedropper hex kolor pipeta" },
  { id: "com.viddie.dice", name: "Dice", words: "d20 roll random kości kostka" },
  { id: "de.tobimori.streamdeck.ifttt", name: "IFTTT", words: "ifttt applet" },
  { id: "com.marlburrow.uptime-kuma", name: "Uptime Kuma", words: "server status monitoring" },
];
const OS = () => (typeof navigator === "undefined" ? "Windows" : /Mac/i.test(navigator.platform || navigator.userAgent) ? "macOS" : /Linux/i.test(navigator.platform || navigator.userAgent) ? "Linux" : "Windows");

type Offer = Found & { plugin: (typeof PLUGIN_FOR)[number] };
/** The plugins to offer, as things to search; none where they were not tried (they were on Windows), none that is installed. */
export const pluginOffers = (actions: ActionDef[]): Offer[] =>
  OS() !== "Windows" ? [] : PLUGIN_FOR.filter((p) => !actions.some((a) => a.id.startsWith(`${p.id}/`))).map((plugin, order) => ({ id: `plug:${plugin.id}`, title: plugin.name, where: "", words: plugin.words, icon: "plug", order, plugin }));

/**
 * Words to start a search with somewhere else in the window: the search on top opens the list of actions or of plugins on
 * what was typed there. The place may be opening just now, so the words wait a moment for it.
 */
type Place = "actions" | "plugins";
const asked: Partial<Record<Place, { words: string; at: number }>> = {};
const listeners = new Set<(place: Place, words: string) => void>();
export function askFor(place: Place, words: string) {
  asked[place] = { words, at: Date.now() };
  listeners.forEach((l) => l(place, words));
}
export const askedFor = (place: Place): string => (Date.now() - (asked[place]?.at ?? 0) < 1500 ? asked[place]!.words : "");
export function onAsked(place: Place, take: (words: string) => void): () => void {
  const l = (p: Place, words: string) => p === place && take(words);
  listeners.add(l);
  return () => void listeners.delete(l);
}
