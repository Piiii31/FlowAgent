import { useCallback, useEffect, useState } from "react";
import { api, type Favorite } from "./api";

/** The flows the person starred, as the app keeps them. */
export function useFavorites(onError: (error: unknown) => void) {
  const [list, setList] = useState<Favorite[]>([]);
  const refresh = useCallback(() => api.favoritesList().then(setList, onError), [onError]);
  useEffect(() => {
    void refresh();
  }, [refresh]);
  return { list, refresh };
}
