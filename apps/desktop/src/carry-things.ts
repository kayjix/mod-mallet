// The things a moved group can take along because it stands on it
// (package 16, `carry.ts`): the places where characters do something, the
// markers the game does not draw and the characters placed in the world,
// all as the objects the views move. Pure.

import type { Carryable } from "./carry.ts";
import type { AreaCharacter, AreaMarker, AreaObject, AreaObjects } from "./generated/area-objects";
import type { ObjectRef } from "./generated/rendered-report";
import type { Move } from "./moves.ts";

/** The key by which collisions and views name an object. */
export const thingKey = (object: { plugin: string; localId: number }) =>
  `${object.plugin.toLowerCase()}:${object.localId}`;

/** What a thing is, for its sign and card. */
export type ThingKind = "action" | "character" | "marker";

/** A thing that can go along, as the object the views move, with what it is linked to. */
export interface CarryThing {
  kind: ThingKind;
  object: AreaObject;
  links: readonly ObjectRef[];
}

/** A placed character as an object the views can pick and move; it has no model. */
export function characterObject(character: AreaCharacter): AreaObject {
  return {
    id: character.object,
    plugin: character.plugin,
    model: "",
    name: character.who ?? character.base ?? null,
    position: character.position,
    rotation: character.rotation,
    scale: 1,
    anchored: false,
  };
}

/** A marker as an object the views can move; it has no model. */
export function markerObject(marker: AreaMarker): AreaObject {
  return {
    id: marker.object,
    plugin: marker.plugin,
    model: "",
    name: null,
    position: marker.position,
    rotation: marker.rotation,
    scale: 1,
    anchored: false,
  };
}

/**
 * Every thing of an area that goes with what it stands on. Furniture the
 * view draws is the drawn object itself; the rest are made objects without
 * a model.
 */
export function carryThings(area: AreaObjects): CarryThing[] {
  const drawn = new Map(area.objects.map((object) => [thingKey(object.id), object]));
  const things: CarryThing[] = [];
  for (const place of area.actions ?? []) {
    const object = drawn.get(thingKey(place.object)) ?? {
      id: place.object,
      plugin: place.plugin,
      model: "",
      name: place.name ?? place.base ?? null,
      position: place.position,
      rotation: place.rotation,
      scale: 1,
      anchored: false,
    };
    things.push({ kind: "action", object, links: place.links ?? [] });
  }
  for (const character of area.characters ?? []) {
    things.push({
      kind: "character",
      object: characterObject(character),
      links: character.links ?? [],
    });
  }
  const places = new Set(things.map((thing) => thingKey(thing.object.id)));
  for (const marker of area.markers ?? []) {
    if (!drawn.has(thingKey(marker.object)) && !places.has(thingKey(marker.object))) {
      things.push({ kind: "marker", object: markerObject(marker), links: marker.links ?? [] });
    }
  }
  return things;
}

/** The things as the rule asks about them: the foot point is where the move so far puts them. */
export function carryablesOf(
  things: readonly CarryThing[],
  moveOf: (object: ObjectRef) => Move | null,
): Carryable[] {
  return things.map(({ object, links }) => {
    const move = moveOf(object.id);
    const [x, y, z] = object.position;
    return {
      key: thingKey(object.id),
      foot: [x + (move?.dx ?? 0), y + (move?.dy ?? 0), z + (move?.dz ?? 0)],
      links: links.map(thingKey),
    };
  });
}

const known = new Map<string, CarryThing>();
/** Who remembered the things now kept; only it may forget them. */
let holder: object | null = null;

/**
 * Keeps the things of the area shown, so that a card or a badge can tell
 * what an object is. What an earlier area (or an earlier scan) had is
 * forgotten: the things of the area now shown are the only ones asked about.
 */
export function rememberThings(area: AreaObjects, owner: object | null = null) {
  known.clear();
  holder = owner;
  for (const thing of carryThings(area)) {
    known.set(thingKey(thing.object.id), thing);
  }
}

/** Forgets every thing kept, when the layer that showed them is gone. */
export function forgetThings(owner: object | null = null) {
  if (owner !== holder) {
    return;
  }
  known.clear();
}

/** The thing that goes with what it stands on that `object` is, if it is one. */
export function thingOf(object: { plugin: string; localId: number }): CarryThing | null {
  return known.get(thingKey(object)) ?? null;
}

/** The placed character `object` is, as the area was read; null for any other object. */
export function characterOf(
  object: { plugin: string; localId: number },
  area: AreaObjects | null,
): AreaCharacter | null {
  const key = thingKey(object);
  return (area?.characters ?? []).find((each) => thingKey(each.object) === key) ?? null;
}
