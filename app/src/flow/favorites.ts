import type { Favorite } from "../api";
import { fileName } from "./form";

/** The favorite the open flow is, if any. Flows are known by name, and by the file name it makes. */
export function favoriteFor(list: Favorite[], name: string): Favorite | undefined {
  const id = fileName(name);
  return list.find((favorite) => favorite.name === name || favorite.id === id);
}

export const isFavorite = (list: Favorite[], name: string) => favoriteFor(list, name) !== undefined;
