import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/** Joins classes, the later ones winning over earlier ones of the same property (a `class` passed to a ui component beats its variant). */
export function cn(...inputs: ClassValue[]): string {
    return twMerge(clsx(inputs));
}
