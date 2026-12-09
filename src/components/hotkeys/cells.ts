import type { Hotkey } from "../../lib/types";

export const COLS = 4;

/** The grid as cells (row-major): each hotkey at its position, gaps undefined, the used rows plus `extraRows` empty ones. */
export function gridCells(hotkeys: Hotkey[], extraRows = 0): (Hotkey | undefined)[] {
    const rows = (hotkeys.length ? Math.floor(Math.max(...hotkeys.map((e) => e.position)) / COLS) + 1 : 0) + extraRows;
    const out: (Hotkey | undefined)[] = Array(rows * COLS).fill(undefined);
    for (const e of hotkeys) out[e.position] = e;
    return out;
}
