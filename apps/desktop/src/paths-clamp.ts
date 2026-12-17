// A sentence cut for a closed card of the page of paths: pure, so that a
// test can run it.

/** How many characters of a sentence show before "more". */
export const CLAMP = 140;

/** `text` cut at the last space before `limit`, with an ellipsis; as it is where short. */
export function clamp(text: string, limit = CLAMP): string {
  if (text.length <= limit) {
    return text;
  }
  const cut = text.slice(0, limit);
  const space = cut.lastIndexOf(" ");
  return `${(space > limit / 2 ? cut.slice(0, space) : cut).trimEnd()}…`;
}
