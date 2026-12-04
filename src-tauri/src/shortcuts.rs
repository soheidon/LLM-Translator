use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::commands::AppState;
use crate::config::ShortcutConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedShortcut {
    pub modifiers: Modifiers,
    pub code: Code,
    pub canonical: String,
}

impl ParsedShortcut {
    pub fn to_tauri_shortcut(&self) -> Shortcut {
        Shortcut::new(Some(self.modifiers), self.code)
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ShortcutSlotStatus {
    pub shortcut: String,
    pub registered: bool,
    pub active: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ShortcutRegistrationReport {
    pub primary: ShortcutSlotStatus,
    pub open_window: ShortcutSlotStatus,
    pub open_history: ShortcutSlotStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    Primary,
    OpenWindow,
    OpenHistory,
}

pub fn parse_shortcut_for_current_os(input: &str) -> Result<ParsedShortcut, String> {
    parse_shortcut_for_os(input, cfg!(target_os = "macos"))
}

pub fn parse_shortcut_for_os(input: &str, is_macos: bool) -> Result<ParsedShortcut, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Shortcut cannot be empty.".to_string());
    }

    let parts: Vec<&str> = trimmed
        .split('+')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();

    if parts.len() < 2 {
        return Err(format!(
            "Shortcut '{}' must include at least one modifier key and a main key.",
            trimmed
        ));
    }

    let mut modifiers = Modifiers::empty();
    for &mod_token in &parts[..parts.len() - 1] {
        let lower = mod_token.to_lowercase();
        let parsed_mod = match lower.as_str() {
            "command" | "cmd" | "super" | "meta" | "⌘" => Modifiers::SUPER,
            "option" | "opt" | "alt" | "⌥" => Modifiers::ALT,
            "control" | "ctrl" | "⌃" => Modifiers::CONTROL,
            "shift" | "⇧" => Modifiers::SHIFT,
            _ => {
                return Err(format!(
                    "Unsupported modifier '{}' in shortcut '{}'.",
                    mod_token, trimmed
                ));
            }
        };
        if modifiers.contains(parsed_mod) {
            return Err(format!(
                "Duplicate modifier '{}' in shortcut '{}'.",
                mod_token, trimmed
            ));
        }
        modifiers |= parsed_mod;
    }

    if modifiers.is_empty() {
        return Err(format!(
            "Shortcut '{}' must include at least one modifier key.",
            trimmed
        ));
    }

    let key_token = parts[parts.len() - 1];
    let (code, canonical_key) = parse_key_code(key_token)
        .ok_or_else(|| format!("Unsupported key '{}' in shortcut '{}'.", key_token, trimmed))?;

    // Guard against hijacking standard copy shortcut
    if code == Code::KeyC
        && (modifiers == Modifiers::SUPER || modifiers == Modifiers::CONTROL)
    {
        return Err(format!(
            "Shortcut '{}' cannot be registered because it conflicts with standard copy.",
            format_canonical(modifiers, &canonical_key, is_macos)
        ));
    }

    // Guard against macOS system "Hide Others" (Command+Option+H)
    if is_macos
        && code == Code::KeyH
        && modifiers == (Modifiers::SUPER | Modifiers::ALT)
    {
        return Err(
            "Command+Option+H conflicts with macOS 'Hide Others' and cannot be used.".to_string(),
        );
    }

    let canonical = format_canonical(modifiers, &canonical_key, is_macos);
    Ok(ParsedShortcut {
        modifiers,
        code,
        canonical,
    })
}

fn format_canonical(modifiers: Modifiers, key: &str, is_macos: bool) -> String {
    let mut tokens: Vec<&str> = Vec::new();
    if is_macos {
        if modifiers.contains(Modifiers::SUPER) {
            tokens.push("Command");
        }
        if modifiers.contains(Modifiers::CONTROL) {
            tokens.push("Control");
        }
        if modifiers.contains(Modifiers::ALT) {
            tokens.push("Option");
        }
        if modifiers.contains(Modifiers::SHIFT) {
            tokens.push("Shift");
        }
    } else {
        if modifiers.contains(Modifiers::CONTROL) {
            tokens.push("Ctrl");
        }
        if modifiers.contains(Modifiers::ALT) {
            tokens.push("Alt");
        }
        if modifiers.contains(Modifiers::SHIFT) {
            tokens.push("Shift");
        }
        if modifiers.contains(Modifiers::SUPER) {
            tokens.push("Super");
        }
    }
    let mut result = tokens.join("+");
    result.push('+');
    result.push_str(key);
    result
}

fn parse_key_code(token: &str) -> Option<(Code, String)> {
    let trimmed = token.trim();
    if trimmed.len() == 1 {
        let ch = trimmed.chars().next()?;
        if ch.is_ascii_alphabetic() {
            let upper = ch.to_ascii_uppercase();
            let code = match upper {
                'A' => Code::KeyA,
                'B' => Code::KeyB,
                'C' => Code::KeyC,
                'D' => Code::KeyD,
                'E' => Code::KeyE,
                'F' => Code::KeyF,
                'G' => Code::KeyG,
                'H' => Code::KeyH,
                'I' => Code::KeyI,
                'J' => Code::KeyJ,
                'K' => Code::KeyK,
                'L' => Code::KeyL,
                'M' => Code::KeyM,
                'N' => Code::KeyN,
                'O' => Code::KeyO,
                'P' => Code::KeyP,
                'Q' => Code::KeyQ,
                'R' => Code::KeyR,
                'S' => Code::KeyS,
                'T' => Code::KeyT,
                'U' => Code::KeyU,
                'V' => Code::KeyV,
                'W' => Code::KeyW,
                'X' => Code::KeyX,
                'Y' => Code::KeyY,
                'Z' => Code::KeyZ,
                _ => return None,
            };
            return Some((code, upper.to_string()));
        }
        if ch.is_ascii_digit() {
            let code = match ch {
                '0' => Code::Digit0,
                '1' => Code::Digit1,
                '2' => Code::Digit2,
                '3' => Code::Digit3,
                '4' => Code::Digit4,
                '5' => Code::Digit5,
                '6' => Code::Digit6,
                '7' => Code::Digit7,
                '8' => Code::Digit8,
                '9' => Code::Digit9,
                _ => return None,
            };
            return Some((code, ch.to_string()));
        }
    }

    let lower = trimmed.to_lowercase();
    let (code, label) = match lower.as_str() {
        "f1" => (Code::F1, "F1"),
        "f2" => (Code::F2, "F2"),
        "f3" => (Code::F3, "F3"),
        "f4" => (Code::F4, "F4"),
        "f5" => (Code::F5, "F5"),
        "f6" => (Code::F6, "F6"),
        "f7" => (Code::F7, "F7"),
        "f8" => (Code::F8, "F8"),
        "f9" => (Code::F9, "F9"),
        "f10" => (Code::F10, "F10"),
        "f11" => (Code::F11, "F11"),
        "f12" => (Code::F12, "F12"),
        "space" => (Code::Space, "Space"),
        "enter" | "return" => (Code::Enter, "Enter"),
        "tab" => (Code::Tab, "Tab"),
        "backspace" => (Code::Backspace, "Backspace"),
        "delete" | "del" => (Code::Delete, "Delete"),
        "escape" | "esc" => (Code::Escape, "Escape"),
        "up" | "arrowup" => (Code::ArrowUp, "Up"),
        "down" | "arrowdown" => (Code::ArrowDown, "Down"),
        "left" | "arrowleft" => (Code::ArrowLeft, "Left"),
        "right" | "arrowright" => (Code::ArrowRight, "Right"),
        "home" => (Code::Home, "Home"),
        "end" => (Code::End, "End"),
        "pageup" => (Code::PageUp, "PageUp"),
        "pagedown" => (Code::PageDown, "PageDown"),
        "minus" | "-" => (Code::Minus, "Minus"),
        "equal" | "=" => (Code::Equal, "Equal"),
        "bracketleft" | "[" => (Code::BracketLeft, "BracketLeft"),
        "bracketright" | "]" => (Code::BracketRight, "BracketRight"),
        "backslash" | "\\" => (Code::Backslash, "Backslash"),
        "semicolon" | ";" => (Code::Semicolon, "Semicolon"),
        "quote" | "'" => (Code::Quote, "Quote"),
        "comma" | "," => (Code::Comma, "Comma"),
        "period" | "." => (Code::Period, "Period"),
        "slash" | "/" => (Code::Slash, "Slash"),
        "backquote" | "`" => (Code::Backquote, "Backquote"),
        _ => return None,
    };

    Some((code, label.to_string()))
}

fn show_and_focus_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn register_single_shortcut(
    app: &AppHandle,
    parsed: &ParsedShortcut,
    action: ShortcutAction,
) -> Result<(), String> {
    let shortcut = parsed.to_tauri_shortcut();
    let canonical = parsed.canonical.clone();

    app.global_shortcut()
        .on_shortcut(shortcut, move |app, _sc, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            match action {
                ShortcutAction::Primary => {
                    let focus = app
                        .state::<AppState>()
                        .config
                        .lock()
                        .map(|c| c.general.focus_on_translate)
                        .unwrap_or(true);
                    if focus {
                        show_and_focus_main_window(app);
                    }
                    println!("[trigger-translate] source=global_shortcut shortcut={}", canonical);
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.emit("trigger-translate", ());
                    }
                }
                ShortcutAction::OpenWindow => {
                    show_and_focus_main_window(app);
                    println!("[open-window] source=global_shortcut shortcut={}", canonical);
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.emit("show-translate", ());
                    }
                }
                ShortcutAction::OpenHistory => {
                    show_and_focus_main_window(app);
                    println!("[open-history] source=global_shortcut shortcut={}", canonical);
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.emit("show-history", ());
                    }
                }
            }
        })
        .map_err(|e| format!("Failed to register '{}': {}", parsed.canonical, e))
}

/// Register shortcuts on startup without silently falling back to a different key.
/// On macOS, primary, open_window, and open_history are all registered independently.
/// On non-macOS (e.g. Windows), only primary is registered to preserve existing behavior.
pub fn register_startup_shortcuts(
    app: &AppHandle,
    config: &ShortcutConfig,
) -> ShortcutRegistrationReport {
    let _ = app.global_shortcut().unregister_all();

    let mut report = ShortcutRegistrationReport {
        primary: ShortcutSlotStatus {
            shortcut: config.primary.clone(),
            registered: false,
            active: true,
            error: None,
        },
        open_window: ShortcutSlotStatus {
            shortcut: config.open_window.clone(),
            registered: false,
            active: cfg!(target_os = "macos"),
            error: None,
        },
        open_history: ShortcutSlotStatus {
            shortcut: config.open_history.clone(),
            registered: false,
            active: cfg!(target_os = "macos"),
            error: None,
        },
    };

    #[cfg(target_os = "macos")]
    let mut seen: Vec<(Modifiers, Code, &str)> = Vec::new();

    // Primary (all platforms)
    match parse_shortcut_for_current_os(&config.primary) {
        Ok(parsed) => {
            #[cfg(target_os = "macos")]
            seen.push((parsed.modifiers, parsed.code, "primary"));
            match register_single_shortcut(app, &parsed, ShortcutAction::Primary) {
                Ok(()) => {
                    report.primary.shortcut = parsed.canonical;
                    report.primary.registered = true;
                }
                Err(e) => {
                    eprintln!("[shortcut] {}", e);
                    report.primary.error = Some(e);
                }
            }
        }
        Err(e) => {
            eprintln!("[shortcut] primary parse error: {}", e);
            report.primary.error = Some(e);
        }
    }

    // open_window & open_history (macOS only; Windows preserves existing behavior where they are not registered)
    #[cfg(target_os = "macos")]
    {
        match parse_shortcut_for_current_os(&config.open_window) {
            Ok(parsed) => {
                if seen
                    .iter()
                    .any(|(m, c, _)| *m == parsed.modifiers && *c == parsed.code)
                {
                    let err = format!(
                        "Shortcut '{}' duplicates another configured shortcut.",
                        parsed.canonical
                    );
                    eprintln!("[shortcut] open_window duplicate: {}", err);
                    report.open_window.error = Some(err);
                } else {
                    seen.push((parsed.modifiers, parsed.code, "open_window"));
                    match register_single_shortcut(app, &parsed, ShortcutAction::OpenWindow) {
                        Ok(()) => {
                            report.open_window.shortcut = parsed.canonical;
                            report.open_window.registered = true;
                        }
                        Err(e) => {
                            eprintln!("[shortcut] {}", e);
                            report.open_window.error = Some(e);
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("[shortcut] open_window parse error: {}", e);
                report.open_window.error = Some(e);
            }
        }

        match parse_shortcut_for_current_os(&config.open_history) {
            Ok(parsed) => {
                if seen
                    .iter()
                    .any(|(m, c, _)| *m == parsed.modifiers && *c == parsed.code)
                {
                    let err = format!(
                        "Shortcut '{}' duplicates another configured shortcut.",
                        parsed.canonical
                    );
                    eprintln!("[shortcut] open_history duplicate: {}", err);
                    report.open_history.error = Some(err);
                } else {
                    seen.push((parsed.modifiers, parsed.code, "open_history"));
                    match register_single_shortcut(app, &parsed, ShortcutAction::OpenHistory) {
                        Ok(()) => {
                            report.open_history.shortcut = parsed.canonical;
                            report.open_history.registered = true;
                        }
                        Err(e) => {
                            eprintln!("[shortcut] {}", e);
                            report.open_history.error = Some(e);
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("[shortcut] open_history parse error: {}", e);
                report.open_history.error = Some(e);
            }
        }
    }

    report
}

/// Validate and apply updated shortcuts atomically.
/// If validation or OS registration fails, rolls back to the previous shortcuts and returns an error.
pub fn apply_updated_shortcuts(
    app: &AppHandle,
    previous: &ShortcutConfig,
    next: &ShortcutConfig,
) -> Result<(ShortcutConfig, ShortcutRegistrationReport), String> {
    let mut normalized = next.clone();

    let parsed_primary = parse_shortcut_for_current_os(&next.primary)
        .map_err(|e| format!("primary: {}", e))?;
    normalized.primary = parsed_primary.canonical.clone();

    #[cfg(target_os = "macos")]
    let (parsed_open_window, parsed_open_history) = {
        let pow = parse_shortcut_for_current_os(&next.open_window)
            .map_err(|e| format!("open_window: {}", e))?;
        let poh = parse_shortcut_for_current_os(&next.open_history)
            .map_err(|e| format!("open_history: {}", e))?;

        if (parsed_primary.modifiers, parsed_primary.code) == (pow.modifiers, pow.code) {
            return Err("open_window: Duplicates primary translation shortcut.".to_string());
        }
        if (parsed_primary.modifiers, parsed_primary.code) == (poh.modifiers, poh.code) {
            return Err("open_history: Duplicates primary translation shortcut.".to_string());
        }
        if (pow.modifiers, pow.code) == (poh.modifiers, poh.code) {
            return Err("open_history: Duplicates open window shortcut.".to_string());
        }

        normalized.open_window = pow.canonical.clone();
        normalized.open_history = poh.canonical.clone();
        (Some(pow), Some(poh))
    };

    #[cfg(not(target_os = "macos"))]
    let (parsed_open_window, parsed_open_history): (Option<ParsedShortcut>, Option<ParsedShortcut>) =
        (None, None);

    // Unregister existing shortcuts, attempt registration, and rollback if any fails
    let _ = app.global_shortcut().unregister_all();

    if let Err(e) = register_single_shortcut(app, &parsed_primary, ShortcutAction::Primary) {
        let _ = register_startup_shortcuts(app, previous);
        return Err(format!("primary: {}", e));
    }

    if let Some(ref pow) = parsed_open_window {
        if let Err(e) = register_single_shortcut(app, pow, ShortcutAction::OpenWindow) {
            let _ = register_startup_shortcuts(app, previous);
            return Err(format!("open_window: {}", e));
        }
    }

    if let Some(ref poh) = parsed_open_history {
        if let Err(e) = register_single_shortcut(app, poh, ShortcutAction::OpenHistory) {
            let _ = register_startup_shortcuts(app, previous);
            return Err(format!("open_history: {}", e));
        }
    }

    let report = ShortcutRegistrationReport {
        primary: ShortcutSlotStatus {
            shortcut: normalized.primary.clone(),
            registered: true,
            active: true,
            error: None,
        },
        open_window: ShortcutSlotStatus {
            shortcut: normalized.open_window.clone(),
            registered: parsed_open_window.is_some(),
            active: cfg!(target_os = "macos"),
            error: None,
        },
        open_history: ShortcutSlotStatus {
            shortcut: normalized.open_history.clone(),
            registered: parsed_open_history.is_some(),
            active: cfg!(target_os = "macos"),
            error: None,
        },
    };

    Ok((normalized, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_macos_command_and_option() {
        let p = parse_shortcut_for_os("Command+Shift+C", true).unwrap();
        assert_eq!(p.modifiers, Modifiers::SUPER | Modifiers::SHIFT);
        assert_eq!(p.code, Code::KeyC);
        assert_eq!(p.canonical, "Command+Shift+C");

        let p2 = parse_shortcut_for_os("cmd + opt + t", true).unwrap();
        assert_eq!(p2.modifiers, Modifiers::SUPER | Modifiers::ALT);
        assert_eq!(p2.code, Code::KeyT);
        assert_eq!(p2.canonical, "Command+Option+T");

        let p3 = parse_shortcut_for_os("⌘⇧C", true);
        assert!(p3.is_err()); // requires '+' separator

        let p4 = parse_shortcut_for_os("⌘+⇧+C", true).unwrap();
        assert_eq!(p4.canonical, "Command+Shift+C");
    }

    #[test]
    fn keeps_explicit_control_distinct_on_macos() {
        let p = parse_shortcut_for_os("Control+Shift+C", true).unwrap();
        assert_eq!(p.modifiers, Modifiers::CONTROL | Modifiers::SHIFT);
        assert_eq!(p.canonical, "Control+Shift+C");
    }

    #[test]
    fn parses_windows_shortcuts_unchanged() {
        let p1 = parse_shortcut_for_os("Ctrl+Shift+C", false).unwrap();
        assert_eq!(p1.modifiers, Modifiers::CONTROL | Modifiers::SHIFT);
        assert_eq!(p1.code, Code::KeyC);
        assert_eq!(p1.canonical, "Ctrl+Shift+C");

        let p2 = parse_shortcut_for_os("Ctrl+Alt+T", false).unwrap();
        assert_eq!(p2.modifiers, Modifiers::CONTROL | Modifiers::ALT);
        assert_eq!(p2.code, Code::KeyT);
        assert_eq!(p2.canonical, "Ctrl+Alt+T");
    }

    #[test]
    fn rejects_invalid_or_reserved_shortcuts() {
        assert!(parse_shortcut_for_os("", true).is_err());
        assert!(parse_shortcut_for_os("C", true).is_err());
        assert!(parse_shortcut_for_os("Command+C", true).is_err());
        assert!(parse_shortcut_for_os("Ctrl+C", false).is_err());
        assert!(parse_shortcut_for_os("Command+Option+H", true).is_err());
        assert!(parse_shortcut_for_os("InvalidMod+C", true).is_err());
        assert!(parse_shortcut_for_os("Command+UnknownKey", true).is_err());
    }
}
