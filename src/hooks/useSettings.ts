import { useState, useEffect, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type { AppConfig, ShortcutRegistrationReport } from '../types/settings';
import type { ProviderConfig } from '../types/provider';
import { normalizePlatform, type PlatformKind } from '../utils/shortcuts';

export function useSettings() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [platform, setPlatform] = useState<PlatformKind>('other');
  const [shortcutStatus, setShortcutStatus] = useState<ShortcutRegistrationReport | null>(null);
  const [loading, setLoading] = useState(true);

  const loadConfig = useCallback(async () => {
    try {
      const [c, rawPlatform, status] = await Promise.all([
        invoke<AppConfig>('get_config'),
        invoke<string>('get_platform').catch(() => 'other'),
        invoke<ShortcutRegistrationReport>('get_shortcut_status').catch(() => null),
      ]);
      setConfig(c);
      setPlatform(normalizePlatform(rawPlatform));
      if (status) {
        setShortcutStatus(status);
      }
    } catch (e) {
      console.error('Failed to load config:', e);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadConfig();
  }, [loadConfig]);

  const saveConfig = useCallback(async (newConfig: AppConfig) => {
    await invoke('save_config', { config: newConfig });
    setConfig(newConfig);
  }, []);

  const updateGeneral = useCallback(async (updates: Partial<AppConfig['general']>) => {
    if (!config) return;
    const newConfig = { ...config, general: { ...config.general, ...updates } };
    await saveConfig(newConfig);
    // Apply always_on_top to window immediately
    if ('always_on_top' in updates) {
      invoke('set_always_on_top', { alwaysOnTop: updates.always_on_top }).catch(() => {});
    }
  }, [config, saveConfig]);

  const updateTranslation = useCallback(async (updates: Partial<AppConfig['translation']>) => {
    if (!config) return;
    const newConfig = { ...config, translation: { ...config.translation, ...updates } };
    await saveConfig(newConfig);
  }, [config, saveConfig]);

  const updateShortcut = useCallback(async (updates: Partial<AppConfig['shortcut']>): Promise<{ ok: boolean; error?: string }> => {
    if (!config) return { ok: false, error: 'Config not loaded' };
    const nextShortcut = { ...config.shortcut, ...updates };
    const touchesKeyBinding =
      'primary' in updates || 'open_window' in updates || 'open_history' in updates;

    if (touchesKeyBinding) {
      try {
        const report = await invoke<ShortcutRegistrationReport>('update_shortcuts', {
          shortcut: nextShortcut,
        });
        setShortcutStatus(report);
        const refreshed = await invoke<AppConfig>('get_config');
        setConfig(refreshed);
        return { ok: true };
      } catch (e) {
        const msg = typeof e === 'string' ? e : (e instanceof Error ? e.message : String(e));
        return { ok: false, error: msg };
      }
    }

    const newConfig = { ...config, shortcut: nextShortcut };
    await saveConfig(newConfig);
    return { ok: true };
  }, [config, saveConfig]);

  const updateHistory = useCallback(async (updates: Partial<AppConfig['history']>) => {
    if (!config) return;
    const newConfig = { ...config, history: { ...config.history, ...updates } };
    await saveConfig(newConfig);
  }, [config, saveConfig]);

  const saveProvider = useCallback(async (provider: ProviderConfig) => {
    await invoke('save_provider', { provider });
    await loadConfig();
  }, [loadConfig]);

  return {
    config,
    platform,
    shortcutStatus,
    loading,
    saveConfig,
    updateGeneral,
    updateTranslation,
    updateShortcut,
    updateHistory,
    saveProvider,
    reload: loadConfig,
  };
}
