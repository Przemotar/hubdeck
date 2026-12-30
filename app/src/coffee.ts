import { api } from "./engine";

export type CoffeePlace = "cup" | "card" | "sent" | "news";
const COFFEE = "https://hubdeck-insights.przemotar.workers.dev/coffee";
const STEP: Record<CoffeePlace, string> = { cup: "help.coffee", card: "card.coffee", sent: "help.coffee", news: "news.coffee" };

export function buyCoffee(from: CoffeePlace) {
  api.insightsStep(STEP[from]);
  void api.letterCoffee().catch(() => {});
  api.openLink(`${COFFEE}?from=${from}`).catch(() => {});
}
