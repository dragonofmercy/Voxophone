// Shared by the lists of the bottom tabs (Recents, Contacts).
export const TH = "h-6 border-0 px-2 text-left text-2xs font-semibold text-muted";
export const TD = "h-6.5 border-0 border-b border-dr px-2 whitespace-nowrap";
/** Header and rows are two tables (the header stays out of the scroll area): fixed layout, same column widths, same scrollbar gutter. */
export const GUTTER = "[scrollbar-gutter:stable]";

/** Where a row's ContextMenu opens. From the keyboard the event has no pointer position: under the row instead. */
export function menuPoint(ev: MouseEvent) {
    const r = (ev.currentTarget as HTMLElement).getBoundingClientRect();
    return ev.clientX || ev.clientY ? { x: ev.clientX, y: ev.clientY } : { x: r.left + 24, y: r.bottom };
}
