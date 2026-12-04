export type PlatformKind = 'macos' | 'windows' | 'linux' | 'other';

export function normalizePlatform(raw: string | null | undefined): PlatformKind {
  if (raw === 'macos') return 'macos';
  if (raw === 'windows') return 'windows';
  if (raw === 'linux') return 'linux';
  return 'other';
}

const KEY_CODE_TO_CANONICAL: Record<string, string> = {
  Space: 'Space',
  Enter: 'Enter',
  Tab: 'Tab',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Escape: 'Escape',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  Minus: 'Minus',
  Equal: 'Equal',
  BracketLeft: 'BracketLeft',
  BracketRight: 'BracketRight',
  Backslash: 'Backslash',
  Semicolon: 'Semicolon',
  Quote: 'Quote',
  Comma: 'Comma',
  Period: 'Period',
  Slash: 'Slash',
  Backquote: 'Backquote',
};

const CANONICAL_KEY_DISPLAY_MAC: Record<string, string> = {
  Space: 'Space',
  Enter: '↩',
  Tab: '⇥',
  Backspace: '⌫',
  Delete: '⌦',
  Escape: '⎋',
  Up: '↑',
  Down: '↓',
  Left: '←',
  Right: '→',
  Minus: '-',
  Equal: '=',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Comma: ',',
  Period: '.',
  Slash: '/',
  Backquote: '`',
};

export function formatShortcutForDisplay(shortcut: string, platform: PlatformKind): string {
  const trimmed = shortcut.trim();
  if (!trimmed) return '';
  if (platform !== 'macos') {
    return trimmed;
  }

  const parts = trimmed.split('+').map(p => p.trim()).filter(Boolean);
  if (parts.length < 2) {
    return trimmed;
  }

  const normalizedParts: string[] = [];
  for (const mod of parts.slice(0, -1)) {
    const lower = mod.toLowerCase();
    if (lower === 'command' || lower === 'cmd' || lower === 'super' || lower === 'meta' || lower === '⌘') {
      normalizedParts.push('Command');
    } else if (lower === 'control' || lower === 'ctrl' || lower === '⌃') {
      normalizedParts.push('Control');
    } else if (lower === 'option' || lower === 'opt' || lower === 'alt' || lower === '⌥') {
      normalizedParts.push('Option');
    } else if (lower === 'shift' || lower === '⇧') {
      normalizedParts.push('Shift');
    } else {
      return trimmed;
    }
  }

  const rawKey = parts[parts.length - 1];
  const displayKey =
    CANONICAL_KEY_DISPLAY_MAC[rawKey] ??
    (rawKey.length === 1 ? rawKey.toUpperCase() : rawKey);

  return [...normalizedParts, displayKey].join(' + ');
}

const MODIFIER_ONLY_KEYS = new Set(['Meta', 'Control', 'Alt', 'Shift', 'OS']);

export type KeyCaptureResult =
  | { kind: 'ignore' }
  | { kind: 'cancel' }
  | { kind: 'error'; error: 'modifier_required' | 'unsupported_key' }
  | { kind: 'shortcut'; value: string };

export function keyboardEventToCanonicalShortcut(
  e: KeyboardEvent,
  platform: PlatformKind,
): KeyCaptureResult {
  if (MODIFIER_ONLY_KEYS.has(e.key)) {
    return { kind: 'ignore' };
  }

  if (e.key === 'Escape' && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) {
    return { kind: 'cancel' };
  }

  let mainKey: string | null = null;
  if (/^Key([A-Z])$/.test(e.code)) {
    mainKey = e.code.slice(3);
  } else if (/^Digit([0-9])$/.test(e.code)) {
    mainKey = e.code.slice(5);
  } else if (/^F([1-9]|1[0-2])$/.test(e.code)) {
    mainKey = e.code;
  } else if (e.code in KEY_CODE_TO_CANONICAL) {
    mainKey = KEY_CODE_TO_CANONICAL[e.code];
  }

  if (!mainKey) {
    return { kind: 'error', error: 'unsupported_key' };
  }

  const mods: string[] = [];
  if (platform === 'macos') {
    if (e.metaKey) mods.push('Command');
    if (e.ctrlKey) mods.push('Control');
    if (e.altKey) mods.push('Option');
    if (e.shiftKey) mods.push('Shift');
  } else {
    if (e.ctrlKey) mods.push('Ctrl');
    if (e.altKey) mods.push('Alt');
    if (e.shiftKey) mods.push('Shift');
    if (e.metaKey) mods.push('Super');
  }

  if (mods.length === 0) {
    return { kind: 'error', error: 'modifier_required' };
  }

  return { kind: 'shortcut', value: [...mods, mainKey].join('+') };
}
