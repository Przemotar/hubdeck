import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ModuleInfo, ModuleKind } from "./deck";
import slotTable from "./slots.generated.json";

const SLOT_TABLE = slotTable as unknown as Record<string, Placement & { verified?: boolean }>;

export const GRID_COLS = 4;
export const GRID_ROWS = 6;

/** The drawing's own units: a cell of the base, its rim around the grid, the room around the board (the glow may
 * spill past the drawing). */
export const U = 100;
export const MARGIN = 20;
export const PAD = 14;
export const GW = GRID_COLS * U;
export const GH = GRID_ROWS * U;
export const CX = GW / 2;
export const CY = GH / 2;

/** Footprint on the 4x6 base grid (columns, rows) with the base standing portrait, unrotated. */
export const FOOTPRINT: Record<ModuleKind, [number, number]> = {
  base: [4, 6],
  keys: [4, 3],
  faders: [4, 2],
  knobs: [2, 2],
  rollers: [4, 1],
  dial: [2, 2],
};

export type Rotation = 0 | 90 | 180 | 270;

export interface Placement {
  col: number;
  row: number;
  rotation: Rotation;
}

export interface Placed extends Placement {
  module: ModuleInfo;
  /** Footprint after rotation. */
  cols: number;
  rows: number;
  /** Unrotated footprint, for drawing the module before rotating it. */
  baseCols: number;
  baseRows: number;
  /** Where the position came from: the user's arrangement, the built-in slot table, or a guess. */
  source: "user" | "table" | "guess";
  known: boolean;
}

export const placementKey = (m: ModuleInfo) => (m.slot ? `${m.kind}@${m.slot}` : null);

export function rotatedSize(kind: ModuleKind, rotation: Rotation): [number, number] {
  const [c, r] = FOOTPRINT[kind];
  return rotation === 90 || rotation === 270 ? [r, c] : [c, r];
}

export function clampToGrid(col: number, row: number, cols: number, rows: number): [number, number] {
  // a module in a connector near the edge hangs over it, but always keeps a cell on the base
  // (owner, 2026-10-19; keys in 1-1-1 on a user's deck, #4)
  return [Math.max(1 - cols, Math.min(GRID_COLS - 1, col)), Math.max(1 - rows, Math.min(GRID_ROWS - 1, row))];
}

const ORDER: ModuleKind[] = ["keys", "faders", "dial", "knobs", "rollers"];

/** The user's arrangement first, then the built-in slot table; the rest go to the first free spot. */
export function placeModules(modules: ModuleInfo[], saved: Record<string, Placement>): Placed[] {
  const attached = modules
    .filter((m) => m.kind !== "base")
    .sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind));
  const used = Array.from({ length: GRID_ROWS }, () => Array<boolean>(GRID_COLS).fill(false));
  const mark = (p: { col: number; row: number; cols: number; rows: number }) => {
    for (let r = p.row; r < p.row + p.rows; r++) for (let c = p.col; c < p.col + p.cols; c++) if (used[r]?.[c] !== undefined) used[r][c] = true;
  };
  const free = (col: number, row: number, cols: number, rows: number) => {
    for (let r = row; r < row + rows; r++) for (let c = col; c < col + cols; c++) if (used[r]?.[c] !== false) return false;
    return true;
  };

  // a cell of a module the user arranged himself (cells over the edge do not count: a module may hang
  // over it); the slot table's places among themselves stay as they were
  const mine = Array.from({ length: GRID_ROWS }, () => Array<boolean>(GRID_COLS).fill(false));
  const taken = (col: number, row: number, cols: number, rows: number) => {
    for (let r = row; r < row + rows; r++) for (let c = col; c < col + cols; c++) if (mine[r]?.[c] === true) return true;
    return false;
  };

  const placed: Placed[] = [];
  const pending: ModuleInfo[] = [];
  // the user's arrangement first, so the slot table's guess for a new module never covers it (a
  // second module of a kind in a slot he never used drew over his dial, 2026-11-01)
  const withUser = [...attached].sort((a, b) => Number(!saved[placementKey(a) ?? ""]) - Number(!saved[placementKey(b) ?? ""]));
  for (const m of withUser) {
    const key = placementKey(m);
    const user = key ? saved[key] : undefined;
    const table = key ? SLOT_TABLE[key] : undefined;
    const p = user ?? table;
    if (!p || (!user && taken(p.col, p.row, ...rotatedSize(m.kind, p.rotation as Rotation)))) {
      pending.push(m);
      continue;
    }
    const rotation = p.rotation as Rotation;
    const [cols, rows] = rotatedSize(m.kind, rotation);
    const [baseCols, baseRows] = FOOTPRINT[m.kind];
    const source: Placed["source"] = user ? "user" : "table";
    const item = { module: m, col: p.col, row: p.row, rotation, cols, rows, baseCols, baseRows, source, known: true };
    mark(item);
    if (user) for (let r = item.row; r < item.row + rows; r++) for (let c = item.col; c < item.col + cols; c++) if (mine[r]?.[c] !== undefined) mine[r][c] = true;
    placed.push(item);
  }
  for (const m of pending) {
    const [cols, rows] = FOOTPRINT[m.kind];
    let spot: [number, number] = [0, 0];
    search: for (let row = 0; row <= GRID_ROWS - rows; row++) {
      for (let col = 0; col <= GRID_COLS - cols; col++) {
        if (free(col, row, cols, rows)) {
          spot = [col, row];
          break search;
        }
      }
    }
    const item = { module: m, col: spot[0], row: spot[1], rotation: 0 as Rotation, cols, rows, baseCols: cols, baseRows: rows, source: "guess" as const, known: false };
    mark(item);
    placed.push(item);
  }
  // in the kinds' order, as before (the drawing and the lists go by it)
  return placed.sort((a, b) => attached.indexOf(a.module) - attached.indexOf(b.module));
}

/** What a drawing of a base turned clockwise by `turn` shows (`box`: x, y, width, height), its modules whole: one that hangs
 * over the edge widens it on that side (keys in 1-1-1, #4). `bw` and `bh`: the board alone, as it is turned. */
export function stageBox(placed: { col: number; row: number; cols: number; rows: number }[], turn: number): { box: [number, number, number, number]; bw: number; bh: number } {
  const sideways = turn % 180 !== 0;
  const bw = (sideways ? GH : GW) + 2 * MARGIN;
  const bh = (sideways ? GW : GH) + 2 * MARGIN;
  // top, right, bottom, left
  const over = placed.reduce((o, p) => [-p.row * U, (p.col + p.cols) * U - GW, (p.row + p.rows) * U - GH, -p.col * U].map((v, i) => Math.max(o[i], v)), [0, 0, 0, 0]);
  // the same as seen on screen once the base is turned (clockwise: left goes to the top)
  const [ot, or, ob, ol] = [0, 1, 2, 3].map((i) => over[(i - turn / 90 + 4) % 4]);
  return { box: [CX - bw / 2 - PAD - ol, CY - bh / 2 - PAD - ot, bw + 2 * PAD + ol + or, bh + 2 * PAD + ot + ob], bw, bh };
}

/** Slot of a placement entry for a module the user owns but has not attached yet. */
export const OWNED_SLOT = "owned";
export const ownedKey = (kind: ModuleKind) => `${kind}@${OWNED_SLOT}`;
/** Kinds of module that can be attached to the base. */
export const MODULE_KINDS: ModuleKind[] = ORDER;
/** Module id of a remembered module that is not attached; its controls are edited like attached ones. */
export const detachedId = (kind: ModuleKind) => `detached:${kind}`;
export const isDetached = (moduleId: string) => moduleId.startsWith("detached:");

/**
 * Modules the user owns that are not attached now: every placement entry (a module seen on the
 * base before, or one added by hand with slot `owned`) whose kind has no attached module, on another hub either (`elsewhere`).
 * Profiles bind controls by kind, so one per kind is enough.
 */
export function detachedKinds(modules: ModuleInfo[], saved: Record<string, Placement>, elsewhere: ModuleKind[] = []): ModuleKind[] {
  const attached = new Set([...modules.map((m) => m.kind), ...elsewhere]);
  const remembered = new Set(Object.keys(saved).map((k) => k.split("@")[0] as ModuleKind));
  return ORDER.filter((k) => remembered.has(k) && !attached.has(k));
}

/** A stand-in for a detached module, so it can be drawn and its controls selected. */
export const detachedModule = (kind: ModuleKind): ModuleInfo => ({ id: detachedId(kind), kind, serial: "", firmware: null, slot: null });

/** Placement keys of every entry of a kind (to forget a module the user no longer owns). */
export const keysOfKind = (saved: Record<string, Placement>, kind: ModuleKind) => Object.keys(saved).filter((k) => k.split("@")[0] === kind);

const inTauri = () => "__TAURI_INTERNALS__" in window;

/** Saved placements plus a setter that persists through the backend. */
export function usePlacements() {
  const [saved, setSaved] = useState<Record<string, Placement>>({});
  useEffect(() => {
    if (inTauri()) invoke<Record<string, Placement>>("placements_get").then(setSaved);
  }, []);
  const save = useCallback((key: string, placement: Placement | null) => {
    setSaved((prev) => {
      const next = { ...prev };
      if (placement) next[key] = placement;
      else delete next[key];
      return next;
    });
    if (inTauri()) invoke("placement_set", { key, placement }).catch((e) => console.error("placement_set", e));
  }, []);
  return { saved, save };
}
