// Reads where models are used from the index of every placed object.

import { useEffect, useMemo, useState } from "react";
import { useSession } from "./Actions";
import type { ModelPlaces } from "./generated/model-places";

/**
 * The places where objects use any of `models`: `undefined` while they are
 * looked up (the first ask reads every plugin of the setup), `null` where
 * the setup cannot be read.
 */
export function useModelPlaces(models: string[]): ModelPlaces | null | undefined {
  const { api, scannedAt } = useSession();
  const key = models.join("|");
  const wanted = useMemo(() => (key === "" ? [] : key.split("|")), [key]);
  const [found, setFound] = useState<{ key: string; places: ModelPlaces | null } | undefined>();
  useEffect(() => {
    let live = true;
    void scannedAt;
    if (wanted.length === 0) {
      return;
    }
    api.modelPlaces(wanted).then(
      (places) => live && setFound({ key, places }),
      () => live && setFound({ key, places: null }),
    );
    return () => {
      live = false;
    };
  }, [api, scannedAt, wanted, key]);
  if (wanted.length === 0) {
    return { placeCount: 0, places: [] };
  }
  return found?.key === key ? found.places : undefined;
}
