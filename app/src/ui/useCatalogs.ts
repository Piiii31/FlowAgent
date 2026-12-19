import { useEffect, useRef, useState } from "react";
import { api, type ModelInfo, type ProviderStatus } from "../api";
import { catalogsToFetch } from "../flow/modelSearch";

/**
 * The model lists of the providers the person has a key for, fetched once each, so the pickers
 * can offer real models and not only the ones saved. A list that fails to load is left empty and
 * tried again the next time the statuses change; the search and the settings page still work.
 */
export function useCatalogs(statuses: ProviderStatus[]): Record<string, ModelInfo[]> {
  const [lists, setLists] = useState<Record<string, ModelInfo[]>>({});
  const asked = useRef(new Set<string>());
  useEffect(() => {
    for (const id of catalogsToFetch(statuses, [...asked.current])) {
      asked.current.add(id);
      // Kept even if the statuses were read again meanwhile: it is not asked for twice.
      api.providerCatalog(id).then(
        (found) => setLists((all) => ({ ...all, [id]: found })),
        () => {
          asked.current.delete(id);
          setLists((all) => ({ ...all, [id]: all[id] ?? [] }));
        },
      );
    }
  }, [statuses]);
  return lists;
}
