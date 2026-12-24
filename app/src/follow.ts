/**
 * A state of the engine kept fresh: first the changes are listened to, then the state is asked for, and an answer that
 * comes after a change is dropped. Asked first (as before 2026-12-21), a change in between was lost, or the older
 * answer covered it: the drawing's edge stayed on the rainbow while the deck wore the scene's colours.
 */
export function follow<T>(listenTo: (on: (v: T) => void) => Promise<() => void>, ask: () => Promise<T>, set: (v: T) => void): () => void {
  let over = false;
  let changed = false;
  const off = listenTo((v) => {
    changed = true;
    if (!over) set(v);
  });
  const get = () => ask().then((v) => void (!over && !changed && set(v)));
  off.then(get, get).catch(() => {});
  return () => {
    over = true;
    off.then((u) => u()).catch(() => {});
  };
}
