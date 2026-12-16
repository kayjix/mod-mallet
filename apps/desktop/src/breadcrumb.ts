// The way to where the user is, as the shell's top bar says it (ADR 0121):
// the page, then the place on it where one is known, then the spot. Pure,
// so that it can be tested without the window.

import type { MapSpot } from "./generated/rendered-report";
import { type PlaceRef, placeName } from "./place-file.ts";
import type { ViewName } from "./views";

/** What of the window's place the breadcrumb can name. */
export interface CrumbPlace {
  view: ViewName;
  focus?: MapSpot | null;
  workSpot?: MapSpot | null;
  pairAt?: [string, string] | null;
  mapMod?: string | null;
  modsAt?: { mod?: string; plugin?: string } | null;
  patchAt?: { label: string } | null;
  placeAt?: PlaceRef | null;
}

/** The longest a crumb is before it is cut with an ellipsis. */
const LONGEST = 40;

/** A name cut to `LONGEST` characters, with an ellipsis where it was longer. */
export function shortCrumb(text: string): string {
  const trimmed = text.trim();
  return trimmed.length > LONGEST ? `${trimmed.slice(0, LONGEST - 1)}…` : trimmed;
}

/** Where a spot is: the world it lies in, or the cell of the interior. */
export function spotPlace(spot: MapSpot): string {
  return spot.location.type === "exterior" ? spot.location.world : spot.location.cell;
}

/**
 * The crumbs of a place: the page's name first, then the place, then the
 * spot, each only where it is known. `page` is the page's name in the
 * window's language.
 */
export function crumbsOf(place: CrumbPlace, page: string): string[] {
  const crumbs = [page];
  switch (place.view) {
    case "collisions": {
      if (place.workSpot != null) {
        crumbs.push(shortCrumb(spotPlace(place.workSpot)), shortCrumb(place.workSpot.objects));
      } else if (place.pairAt != null) {
        crumbs.push(shortCrumb(`${place.pairAt[0]} + ${place.pairAt[1]}`));
      }
      break;
    }
    case "map": {
      if (place.focus != null) {
        crumbs.push(shortCrumb(spotPlace(place.focus)), shortCrumb(place.focus.objects));
      } else if (place.mapMod != null) {
        crumbs.push(shortCrumb(place.mapMod));
      }
      break;
    }
    case "mods": {
      const at = place.modsAt?.mod ?? place.modsAt?.plugin;
      if (at !== undefined) {
        crumbs.push(shortCrumb(at));
      }
      break;
    }
    case "place": {
      if (place.placeAt != null) {
        crumbs.push(shortCrumb(placeName(place.placeAt)));
      }
      break;
    }
    case "patch": {
      if (place.patchAt != null) {
        crumbs.push(shortCrumb(place.patchAt.label));
      }
      break;
    }
    default:
      break;
  }
  return crumbs;
}
