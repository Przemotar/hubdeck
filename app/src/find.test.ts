import { describe, expect, it } from "vitest";
import { plain, search, type Found } from "./find";

const item = (id: string, title: string, words = "", order = 0): Found => ({ id, title, words, where: "", icon: "", order });
const all = [
  item("screens", "Jasność ekranów (klawisze i dial)", "ciemniej jaśniej", 0),
  item("leds", "Jasność diod", "ciemniej led", 1),
  item("new", "Nowy profil", "dodaj utwórz", 2),
  item("spotify", "Spotify", "połącz konto", 50),
  item("like", "Polub", "Spotify like", 300),
];
const ids = (q: string) => search(all, q).map((x) => x.id);

describe("the search over the window", () => {
  it("finds by other words people use, in the list's order", () => expect(ids("ciemniej")).toEqual(["screens", "leds"]));
  it("needs no accents", () => {
    expect(plain("Jasność łączy")).toBe("jasnosc laczy");
    expect(ids("jasnosc ekranow")).toEqual(["screens"]);
  });
  it("puts the thing itself before what mentions it", () => expect(ids("spotify")).toEqual(["spotify", "like"]));
  it("every word has to fit", () => expect(ids("nowy spotify")).toEqual([]));
  it("takes an inflected end of a longer word", () => expect(ids("ekranami")).toEqual(["screens"]));
  it("nothing typed finds nothing", () => expect(ids("  ")).toEqual([]));
});
