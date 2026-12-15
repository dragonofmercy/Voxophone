import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/** Joins classes, the later ones winning over earlier ones of the same property (a `class` passed to a ui component beats its variant). */
export function cn(...inputs: ClassValue[]): string {
    return twMerge(clsx(inputs));
}

/** Fixed position of a popover list `height` px tall: under `field`, or above it when it does not fit below in the window. */
export function listPlace(field: HTMLElement, height: number): Record<string, string> {
    const r = field.getBoundingClientRect();
    const below = window.innerHeight - r.bottom;
    const up = below < height && r.top > below;
    return { left: `${r.left}px`, width: `${r.width}px`, ...(up ? { bottom: `${window.innerHeight - r.top + 4}px` } : { top: `${r.bottom + 4}px` }) };
}
