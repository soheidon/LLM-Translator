import { useState, useRef, useCallback, useEffect } from 'react';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';

export type UpdaterState =
  | 'idle'
  | 'checking'
  | 'up_to_date'
  | 'available'
  | 'downloading'
  | 'installing'
  | 'error';

export interface UseUpdaterResult {
  state: UpdaterState;
  availableVersion: string | null;
  progressPercent: number | null;
  errorMessage: string | null;
  checkForUpdates: () => Promise<void>;
  installUpdate: () => Promise<void>;
}

const TRANSIENT_RESET_MS = 3000;

export function useUpdater(): UseUpdaterResult {
  const [state, setState] = useState<UpdaterState>('idle');
  const [availableVersion, setAvailableVersion] = useState<string | null>(null);
  const [progressPercent, setProgressPercent] = useState<number | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const pendingUpdateRef = useRef<Update | null>(null);
  const resetTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const busyRef = useRef(false);
  const mountedRef = useRef(true);

  const clearResetTimer = useCallback(() => {
    if (resetTimerRef.current) {
      clearTimeout(resetTimerRef.current);
      resetTimerRef.current = null;
    }
  }, []);

  const closePendingUpdate = useCallback(() => {
    const u = pendingUpdateRef.current;
    pendingUpdateRef.current = null;
    if (u) {
      void u.close().catch(() => {});
    }
  }, []);

  const scheduleIdleReset = useCallback(() => {
    clearResetTimer();
    resetTimerRef.current = setTimeout(() => {
      if (mountedRef.current && !busyRef.current) {
        setState('idle');
      }
    }, TRANSIENT_RESET_MS);
  }, [clearResetTimer]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      clearResetTimer();
      closePendingUpdate();
    };
  }, [clearResetTimer, closePendingUpdate]);

  const checkForUpdates = useCallback(async () => {
    if (busyRef.current) return;
    busyRef.current = true;
    clearResetTimer();
    setErrorMessage(null);
    setProgressPercent(null);
    setState('checking');

    try {
      const update = await check();
      if (!mountedRef.current) {
        if (update) void update.close().catch(() => {});
        return;
      }

      if (update) {
        closePendingUpdate();
        pendingUpdateRef.current = update;
        setAvailableVersion(update.version);
        setState('available');
      } else {
        closePendingUpdate();
        setAvailableVersion(null);
        setState('up_to_date');
        scheduleIdleReset();
      }
    } catch (err) {
      console.error('[updater] check failed:', err);
      if (!mountedRef.current) return;
      closePendingUpdate();
      setAvailableVersion(null);
      setErrorMessage(err instanceof Error ? err.message : String(err));
      setState('error');
      scheduleIdleReset();
    } finally {
      busyRef.current = false;
    }
  }, [clearResetTimer, closePendingUpdate, scheduleIdleReset]);

  const installUpdate = useCallback(async () => {
    if (busyRef.current) return;
    const update = pendingUpdateRef.current;
    if (!update) return;

    busyRef.current = true;
    clearResetTimer();
    setErrorMessage(null);
    setProgressPercent(null);
    setState('downloading');

    let downloaded = 0;
    let contentLength = 0;

    try {
      await update.downloadAndInstall((event) => {
        if (!mountedRef.current) return;
        switch (event.event) {
          case 'Started':
            contentLength = event.data.contentLength ?? 0;
            downloaded = 0;
            setProgressPercent(contentLength > 0 ? 0 : null);
            break;
          case 'Progress':
            downloaded += event.data.chunkLength;
            if (contentLength > 0) {
              const pct = Math.min(100, Math.round((downloaded / contentLength) * 100));
              setProgressPercent(pct);
            }
            break;
          case 'Finished':
            setProgressPercent(100);
            setState('installing');
            break;
        }
      });

      if (!mountedRef.current) return;
      setState('installing');
      pendingUpdateRef.current = null;
      await relaunch();
    } catch (err) {
      console.error('[updater] download/install failed:', err);
      if (!mountedRef.current) return;
      closePendingUpdate();
      setAvailableVersion(null);
      setProgressPercent(null);
      setErrorMessage(err instanceof Error ? err.message : String(err));
      setState('error');
      scheduleIdleReset();
    } finally {
      busyRef.current = false;
    }
  }, [clearResetTimer, closePendingUpdate, scheduleIdleReset]);

  return {
    state,
    availableVersion,
    progressPercent,
    errorMessage,
    checkForUpdates,
    installUpdate,
  };
}
