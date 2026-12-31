/**
 * One validation run shared by the file tree and the problems panel.
 */

import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { orFallback } from '@/lib/errors/settle';
import { useEditor } from '@/lib/tf2-hud/store';
import { extOf, isTextPath } from '@/lib/tf2-hud/project/paths';
import { useValidation, type ValidationResult } from '@/lib/tf2-hud/use-validation';

interface Value extends ValidationResult {
  scopeAll: boolean;
  setScopeAll(v: boolean): void;
  /** The files that are to be checked are still on their way. */
  loading: boolean;
  /** Of all files, those that could not be read, and so were not checked. */
  unread: number;
}

const isRead = (path: string) => isTextPath(path) && extOf(path) !== 'vmt';

const Ctx = createContext<Value | null>(null);

export function ValidationProvider({ children }: { children: ReactNode }) {
  const [scopeAll, setScopeAll] = useState(false);
  const overlay = useEditor((s) => s.overlay);
  const baseIndex = useEditor((s) => s.baseIndex);
  const scope = useMemo(() => {
    if (!scopeAll) return undefined;
    const set = new Set<string>(baseIndex ? baseIndex.files.keys() : []);
    for (const [p, c] of overlay) {
      if (c === null) set.delete(p);
      else set.add(p);
    }
    return [...set].filter(isTextPath);
  }, [scopeAll, overlay, baseIndex]);
  const result = useValidation(scope);

  // Only a file that is here can be checked. Of a material nothing but its name is, and there are thousands.
  const ensureFiles = useEditor((s) => s.ensureFiles);
  const readText = useEditor((s) => s.readText);
  const baseVersion = useEditor((s) => s.baseVersion);
  const [loading, setLoading] = useState(false);
  useEffect(() => {
    if (!scopeAll || !baseIndex) return;
    let current = true;
    setLoading(true);
    void ensureFiles([...baseIndex.files.keys()].filter(isRead))
      // What came is checked, and the rest is counted.
      .catch(() => orFallback(ensureFiles([]), undefined, { source: 'tf2-hud:validation' }))
      .finally(() => current && setLoading(false));
    return () => {
      current = false;
    };
  }, [scopeAll, baseIndex, ensureFiles]);
  const unread = useMemo(
    () => (scope ?? []).filter((path) => isRead(path) && readText(path) === undefined).length,
    // `overlay` (through `scope`) and `baseVersion` are what `readText` reads.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [scope, readText, baseVersion],
  );

  const value = useMemo(
    () => ({
      ...result,
      scopeAll,
      setScopeAll,
      loading: scopeAll && loading,
      unread,
    }),
    [result, scopeAll, loading, unread],
  );
  return <Ctx value={value}>{children}</Ctx>;
}

export function useValidationContext(): Value {
  const v = useContext(Ctx);
  if (!v) throw new Error('useValidationContext outside ValidationProvider');
  return v;
}
