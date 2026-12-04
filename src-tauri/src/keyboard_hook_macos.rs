use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

type CFIndex = isize;
type CFTypeRef = *const c_void;
type CFMachPortRef = *mut c_void;
type CFRunLoopSourceRef = *mut c_void;
type CFRunLoopRef = *mut c_void;
type CFStringRef = *const c_void;
type CGEventTapProxy = *mut c_void;
type CGEventRef = *mut c_void;
type CGEventMask = u64;

const K_CG_SESSION_EVENT_TAP: u32 = 1;
const K_CG_HEAD_INSERT_EVENT_TAP: u32 = 0;
const K_CG_EVENT_TAP_OPTION_LISTEN_ONLY: u32 = 1;

const K_CG_EVENT_KEY_DOWN: u32 = 10;
const K_CG_EVENT_FLAGS_CHANGED: u32 = 12;
const K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFFFFFE;
const K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFFFFFF;

const K_CG_KEYBOARD_EVENT_KEYCODE: u32 = 9;
const K_CG_KEYBOARD_EVENT_AUTOREPEAT: u32 = 8;

const K_CG_EVENT_FLAG_MASK_SHIFT: u64 = 0x0002_0000;
const K_CG_EVENT_FLAG_MASK_CONTROL: u64 = 0x0004_0000;
const K_CG_EVENT_FLAG_MASK_ALTERNATE: u64 = 0x0008_0000;
const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 0x0010_0000;

const K_VK_ANSI_C: i64 = 8;

type CGEventTapCallBack = unsafe extern "C" fn(
    proxy: CGEventTapProxy,
    event_type: u32,
    event: CGEventRef,
    user_info: *mut c_void,
) -> CGEventRef;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: CGEventMask,
        callback: CGEventTapCallBack,
        user_info: *mut c_void,
    ) -> CFMachPortRef;
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
    fn CGEventGetFlags(event: CGEventRef) -> u64;
    fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopCommonModes: CFStringRef;
    fn CFMachPortCreateRunLoopSource(
        allocator: CFTypeRef,
        port: CFMachPortRef,
        order: CFIndex,
    ) -> CFRunLoopSourceRef;
    fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
    fn CFRunLoopRun();
    fn CFRelease(cf: CFTypeRef);
}

struct HookState {
    app_handle: AppHandle,
    threshold_ms: u64,
    command_session_active: bool,
    last_cmd_c: Option<Instant>,
    tap_port: usize,
}

static HOOK_STATE: Mutex<Option<HookState>> = Mutex::new(None);
static HOOK_STARTED: AtomicBool = AtomicBool::new(false);
static HOOK_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn is_accessibility_trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

pub fn is_hook_running() -> bool {
    HOOK_STARTED.load(Ordering::SeqCst)
}

pub fn set_double_copy_enabled(app_handle: AppHandle, enabled: bool, threshold_ms: u32) {
    HOOK_ENABLED.store(enabled, Ordering::SeqCst);
    if enabled {
        start_global_hook(app_handle, threshold_ms);
    } else if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(state) = guard.as_mut() {
            state.command_session_active = false;
            state.last_cmd_c = None;
        }
    }
}

fn show_and_focus_window(app_handle: &AppHandle) {
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window("main") {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    });
}

unsafe extern "C" fn event_tap_callback(
    _proxy: CGEventTapProxy,
    event_type: u32,
    event: CGEventRef,
    _user_info: *mut c_void,
) -> CGEventRef {
    if event_type == K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT
        || event_type == K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT
    {
        if let Ok(guard) = HOOK_STATE.lock() {
            if let Some(state) = guard.as_ref() {
                if state.tap_port != 0 {
                    CGEventTapEnable(state.tap_port as CFMachPortRef, true);
                }
            }
        }
        return event;
    }

    if !HOOK_ENABLED.load(Ordering::SeqCst) {
        return event;
    }

    let flags = CGEventGetFlags(event);
    let cmd_pressed = (flags & K_CG_EVENT_FLAG_MASK_COMMAND) != 0;
    let other_mods = (flags
        & (K_CG_EVENT_FLAG_MASK_SHIFT
            | K_CG_EVENT_FLAG_MASK_ALTERNATE
            | K_CG_EVENT_FLAG_MASK_CONTROL))
        != 0;

    if event_type == K_CG_EVENT_FLAGS_CHANGED {
        if let Ok(mut guard) = HOOK_STATE.lock() {
            if let Some(state) = guard.as_mut() {
                if cmd_pressed && !other_mods {
                    state.command_session_active = true;
                } else if !cmd_pressed {
                    state.command_session_active = false;
                }
            }
        }
        return event;
    }

    if event_type == K_CG_EVENT_KEY_DOWN {
        let keycode = CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE);
        let is_autorepeat = CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_AUTOREPEAT) != 0;

        if keycode == K_VK_ANSI_C && !is_autorepeat {
            if cmd_pressed && !other_mods {
                let now = Instant::now();
                let triggered = {
                    let mut guard = match HOOK_STATE.lock() {
                        Ok(g) => g,
                        Err(_) => return event,
                    };
                    if let Some(state) = guard.as_mut() {
                        if !state.command_session_active {
                            state.command_session_active = true;
                        }
                        if let Some(prev) = state.last_cmd_c {
                            let elapsed = now.duration_since(prev).as_millis();
                            if elapsed <= state.threshold_ms as u128 {
                                state.last_cmd_c = None;
                                Some((state.app_handle.clone(), state.threshold_ms, elapsed))
                            } else {
                                state.last_cmd_c = Some(now);
                                None
                            }
                        } else {
                            state.last_cmd_c = Some(now);
                            None
                        }
                    } else {
                        None
                    }
                };

                if let Some((handle, th, elapsed)) = triggered {
                    // Wait briefly so the source application finishes writing to NSPasteboard
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(50));
                        let focus = handle
                            .state::<crate::commands::AppState>()
                            .config
                            .lock()
                            .map(|c| c.general.focus_on_translate)
                            .unwrap_or(true);
                        if focus {
                            show_and_focus_window(&handle);
                        }
                        println!(
                            "[trigger-translate] source=macos_double_copy threshold={}ms elapsed={}ms",
                            th, elapsed
                        );
                        let _ = handle.emit("trigger-translate", ());
                    });
                }
            } else if let Ok(mut guard) = HOOK_STATE.lock() {
                if let Some(state) = guard.as_mut() {
                    state.last_cmd_c = None;
                }
            }
        } else if let Ok(mut guard) = HOOK_STATE.lock() {
            if let Some(state) = guard.as_mut() {
                if keycode != K_VK_ANSI_C {
                    state.last_cmd_c = None;
                }
            }
        }
    }

    event
}

pub fn start_global_hook(app_handle: AppHandle, threshold_ms: u32) {
    HOOK_ENABLED.store(true, Ordering::SeqCst);

    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(state) = guard.as_mut() {
            state.threshold_ms = threshold_ms as u64;
            state.app_handle = app_handle;
            return;
        }
        *guard = Some(HookState {
            app_handle,
            threshold_ms: threshold_ms as u64,
            command_session_active: false,
            last_cmd_c: None,
            tap_port: 0,
        });
    }

    if HOOK_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }

    std::thread::spawn(|| unsafe {
        let mask: CGEventMask =
            (1u64 << K_CG_EVENT_KEY_DOWN) | (1u64 << K_CG_EVENT_FLAGS_CHANGED);
        let tap = CGEventTapCreate(
            K_CG_SESSION_EVENT_TAP,
            K_CG_HEAD_INSERT_EVENT_TAP,
            K_CG_EVENT_TAP_OPTION_LISTEN_ONLY,
            mask,
            event_tap_callback,
            std::ptr::null_mut(),
        );

        if tap.is_null() {
            eprintln!(
                "[keyboard_hook_macos] Failed to create CGEventTap (Accessibility permission may be required)"
            );
            HOOK_STARTED.store(false, Ordering::SeqCst);
            return;
        }

        if let Ok(mut guard) = HOOK_STATE.lock() {
            if let Some(state) = guard.as_mut() {
                state.tap_port = tap as usize;
            }
        }

        let source = CFMachPortCreateRunLoopSource(std::ptr::null(), tap, 0);
        if source.is_null() {
            eprintln!("[keyboard_hook_macos] Failed to create CFRunLoopSource");
            CFRelease(tap as CFTypeRef);
            HOOK_STARTED.store(false, Ordering::SeqCst);
            return;
        }

        let run_loop = CFRunLoopGetCurrent();
        CFRunLoopAddSource(run_loop, source, kCFRunLoopCommonModes);
        CGEventTapEnable(tap, true);
        println!(
            "[keyboard_hook_macos] CGEventTap started (trusted={})",
            is_accessibility_trusted()
        );
        CFRunLoopRun();

        CFRelease(source as CFTypeRef);
        CFRelease(tap as CFTypeRef);
        HOOK_STARTED.store(false, Ordering::SeqCst);
    });
}
