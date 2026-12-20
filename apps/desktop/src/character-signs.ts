// The characters placed in the world (package 16), drawn over the 3D view
// as a figure sign: a round head over a body, in one colour for
// every character, ringed where picked, with a dashed line from where they stood when a
// move carries them. Pure canvas drawing; the view brings the projection.

import type { AreaCharacter } from "./generated/area-objects";
import type { ObjectRef } from "./generated/rendered-report";
import type { Move } from "./moves";

/** Where a character's sign was drawn, for picking. */
export interface CharacterHit {
  character: AreaCharacter;
  x: number;
  y: number;
}

/** How close to a sign a click has to land, in pixels. */
const HIT = 13;

/** Where a character stands with its move. */
export function characterAt(character: AreaCharacter, move: Move | null): [number, number, number] {
  const [x, y, z] = character.position;
  return [x + (move?.dx ?? 0), y + (move?.dy ?? 0), z + (move?.dz ?? 0)];
}

/** Draws a figure sign over each character; returns where each was drawn. */
export function paintCharacters(
  context: CanvasRenderingContext2D,
  toScreen: (point: [number, number, number]) => { x: number; y: number } | null,
  characters: readonly AreaCharacter[],
  options: {
    moves: (object: ObjectRef) => Move | null;
    hidden: (object: ObjectRef) => boolean;
    picked: string | null;
    key: (object: ObjectRef) => string;
  },
): CharacterHit[] {
  const hits: CharacterHit[] = [];
  context.save();
  for (const character of characters) {
    const move = options.moves(character.object);
    const at = characterAt(character, move);
    // The sign floats a little above the feet.
    const shown = toScreen([at[0], at[1], at[2] + 70]);
    if (shown === null) {
      continue;
    }
    if (move !== null) {
      const from = toScreen([
        character.position[0],
        character.position[1],
        character.position[2] + 70,
      ]);
      if (from !== null) {
        context.save();
        context.setLineDash([4, 4]);
        context.strokeStyle = "rgb(255 255 255 / 70%)";
        context.lineWidth = 1.5;
        context.beginPath();
        context.moveTo(from.x, from.y);
        context.lineTo(shown.x, shown.y);
        context.stroke();
        context.restore();
      }
    }
    const picked = options.picked === options.key(character.object);
    context.globalAlpha = options.hidden(character.object) ? 0.35 : 0.95;
    context.beginPath();
    context.arc(shown.x, shown.y, 11, 0, Math.PI * 2);
    context.fillStyle = "#7b3fa0";
    context.fill();
    context.lineWidth = picked ? 3 : 1.5;
    context.strokeStyle = picked ? "#ffffff" : "#1b1b1b";
    context.stroke();
    // The figure: a head and shoulders.
    context.fillStyle = "#ffffff";
    context.beginPath();
    context.arc(shown.x, shown.y - 3.5, 3, 0, Math.PI * 2);
    context.fill();
    context.beginPath();
    context.arc(shown.x, shown.y + 8, 6.5, Math.PI * 1.15, Math.PI * 1.85);
    context.lineTo(shown.x, shown.y + 8);
    context.closePath();
    context.fill();
    context.globalAlpha = 1;
    hits.push({ character, x: shown.x, y: shown.y });
  }
  context.restore();
  return hits;
}

/** The character whose sign lies under a point, in the pixels the signs were drawn in. */
export function characterUnder(hits: readonly CharacterHit[], x: number, y: number) {
  let best: { character: AreaCharacter; distance: number } | null = null;
  for (const hit of hits) {
    const distance = Math.hypot(hit.x - x, hit.y - y);
    if (distance <= HIT && (best === null || distance < best.distance)) {
      best = { character: hit.character, distance };
    }
  }
  return best?.character ?? null;
}
