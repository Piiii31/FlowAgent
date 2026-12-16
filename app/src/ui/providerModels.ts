import { createContext } from "react";

/** The models looked up on each provider, by its name, for the pickers to offer. */
export const ProviderModels = createContext<Record<string, string[]>>({});

/** Opens the page where other providers are set up. A picker offers it as its last entry when given. */
export const OtherModelsLink = createContext<(() => void) | null>(null);
