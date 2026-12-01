// Minimal shim for @emotion/hash (djb2 string hash).
//
// @emotion/hash ships TypeScript source only (no compiled JS in dist/), and
// its files under OneDrive cannot be read by rolldown in this environment.
// Griffel uses this to hash CSS class names; any consistent string hash works.
export default function hash(str: string): number {
  let h = 5381;
  for (let i = 0; i < str.length; i++) {
    h = ((h << 5) + h) + str.charCodeAt(i);
    h = h & h; // coerce to signed 32-bit integer
  }
  return h;
}
