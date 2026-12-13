import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "./api";
import { fromReport, type ConnectorState } from "./flow/connectorStatus";
import type { McpServer } from "./flow/types";

const KEYS_CHANGED = "flowagent:keys";

/** A key was saved somewhere, so what could not be checked is worth another go. */
export const keysChanged = () => window.dispatchEvent(new Event(KEYS_CHANGED));

const CHECKING: ConnectorState = { status: "checking", missing: [] };

/**
 * The state of each connector of the flow, by name. What was found for the same
 * settings in the same folder is kept, so moving about does not ask again. Only
 * connectors that were approved are started; the rest say "not checked".
 */
export function useConnectors(servers: McpServer[], folder: string) {
  const [found, setFound] = useState<ReadonlyMap<string, ConnectorState>>(new Map());
  const asked = useRef(new Set<string>());
  const key = useCallback(
    (server: McpServer) => JSON.stringify([folder, server.config]),
    [folder],
  );

  const ask = useCallback(
    (server: McpServer, approve = false) => {
      const at = key(server);
      const keep = (state: ConnectorState) => setFound((now) => new Map(now).set(at, state));
      asked.current.add(at);
      keep(CHECKING);
      api.connectorStatus(server.name, server.config, folder, approve).then(
        (report) => keep(fromReport(report)),
        () => keep({ status: "unknown", missing: [] }),
      );
    },
    [folder, key],
  );

  useEffect(() => {
    if (!folder) return;
    for (const server of servers) if (!asked.current.has(key(server))) ask(server);
  }, [servers, folder, key, ask]);

  useEffect(() => {
    const again = () => {
      for (const server of servers) {
        const status = found.get(key(server))?.status;
        if (status && status !== "connected" && status !== "checking") ask(server);
      }
    };
    window.addEventListener(KEYS_CHANGED, again);
    return () => window.removeEventListener(KEYS_CHANGED, again);
  }, [servers, found, key, ask]);

  const states = useMemo(
    () =>
      Object.fromEntries(servers.map((server) => [server.name, found.get(key(server))])) as Record<
        string,
        ConnectorState | undefined
      >,
    [servers, found, key],
  );

  return { states, ask };
}
