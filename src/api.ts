import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

export function call<T>(command: string, args?: Record<string, unknown>) {
  return invoke<T>(command, args);
}

export function errorText(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

export function useRecords<T>(command: string, key: string | number | null, keyName: string, revision: number) {
  const [loaded, setLoaded] = useState<{ key: typeof key; items: T[]; error?: string }>();
  useEffect(() => {
    if (key === null) return;
    let current = true;
    call<T[]>(command, { [keyName]: key }).then(
      (items) => { if (current) setLoaded({ key, items }); },
      (error) => { if (current) setLoaded({ key, items: [], error: errorText(error) }); },
    );
    return () => { current = false; };
  }, [command, key, keyName, revision]);
  return loaded?.key === key ? loaded : undefined;
}
