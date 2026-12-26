const ROOT_PX = 16;

/**
 * A size for very large words that still grow with the text size of the phone, but not beyond their place.
 * Android multiplies every size of a text, also one in pixels, so no style alone can hold a limit.
 */
export function limitedText(px: number, mostPx: number): string {
  const zoom = parseFloat(getComputedStyle(document.documentElement).fontSize) / ROOT_PX || 1;
  return `${Math.min(px, mostPx / zoom)}px`;
}
