use crate::config::HotkeyConfig;
use crate::error::recover_mutex;
pub use global_hotkey;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use std::sync::{Arc, Mutex};
use yap_scenes::shortcut_rules::ShortcutBinding;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeyRole {
    Dictation,
    Ask,
    Translate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyTriggerState {
    Pressed,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyEvent {
    pub role: HotkeyRole,
    pub state: HotkeyTriggerState,
}

#[derive(Default, Clone)]
pub struct NativeRoleMap {
    pub fn_only: Option<HotkeyRole>,
    pub fn_space: Option<HotkeyRole>,
    pub fn_left_shift: Option<HotkeyRole>,
    /// `Option+LeftShift` cannot use Carbon/`global-hotkey` (Shift is a modifier key),
    /// so it rides the same `CGEventTap` as the Fn chords.
    pub option_left_shift: Option<HotkeyRole>,
}

/// Manages the macOS `CGEventTap` for `Fn`, `Fn+Space`, `Fn+LeftShift`, and
/// `Option+LeftShift` shortcuts.
/// Standard shortcuts (`Cmd+...`, `Option+Space`, …) are registered on the main thread via
/// `global_hotkey::GlobalHotKeyManager` in `yap-app`.
pub struct NativeHotkeyController {
    native_roles: Arc<Mutex<NativeRoleMap>>,
}

impl NativeHotkeyController {
    pub fn new(on_event: impl Fn(HotkeyEvent) + Send + Sync + 'static) -> (Self, Option<String>) {
        let on_event: Arc<dyn Fn(HotkeyEvent) + Send + Sync> = Arc::new(on_event);
        let native_roles = Arc::new(Mutex::new(NativeRoleMap::default()));

        #[cfg(target_os = "macos")]
        let native_err =
            macos_native::start_fn_tap(Arc::clone(&native_roles), Arc::clone(&on_event)).err();
        #[cfg(not(target_os = "macos"))]
        let native_err: Option<String> = {
            let _ = on_event;
            None
        };

        (Self { native_roles }, native_err)
    }

    pub fn update_native_roles(&self, config: &HotkeyConfig) {
        let mut native = NativeRoleMap::default();
        for (role, binding) in [
            (HotkeyRole::Dictation, &config.dictation),
            (HotkeyRole::Ask, &config.ask),
            (HotkeyRole::Translate, &config.translate),
        ] {
            if !binding.primary.trim().is_empty() {
                assign_native_role(role, binding, &mut native);
            }
        }
        *recover_mutex(&self.native_roles, "native_roles") = native;
    }
}

pub fn is_native_binding(binding: &ShortcutBinding) -> bool {
    let mut map = NativeRoleMap::default();
    assign_native_role(HotkeyRole::Dictation, binding, &mut map)
}

fn assign_native_role(
    role: HotkeyRole,
    binding: &ShortcutBinding,
    native: &mut NativeRoleMap,
) -> bool {
    let p = binding.primary.to_ascii_lowercase();
    if binding.modifiers.is_empty() && p == "fn" {
        native.fn_only = Some(role);
        return true;
    }
    if binding.modifiers.len() == 1 && binding.modifiers[0].eq_ignore_ascii_case("fn") {
        if p == "space" {
            native.fn_space = Some(role);
            return true;
        }
        if p == "leftshift" {
            native.fn_left_shift = Some(role);
            return true;
        }
    }
    if binding.modifiers.len() == 1
        && matches!(
            binding.modifiers[0].to_ascii_lowercase().as_str(),
            "option" | "alt" | "leftoption" | "leftalt"
        )
        && p == "leftshift"
    {
        native.option_left_shift = Some(role);
        return true;
    }
    false
}

pub fn parse_global_hotkey(binding: &ShortcutBinding) -> Option<HotKey> {
    if binding.primary.trim().is_empty() || is_native_binding(binding) {
        return None;
    }
    let mut mods = Modifiers::empty();
    for m in &binding.modifiers {
        match m.to_ascii_lowercase().as_str() {
            "command" | "cmd" | "super" | "leftcmd" => mods |= Modifiers::META,
            "control" | "ctrl" | "leftctrl" => mods |= Modifiers::CONTROL,
            "option" | "alt" | "leftoption" | "leftalt" => mods |= Modifiers::ALT,
            "shift" | "leftshift" | "rightshift" => mods |= Modifiers::SHIFT,
            _ => return None,
        }
    }
    let code = parse_code(&binding.primary)?;
    Some(HotKey::new((!mods.is_empty()).then_some(mods), code))
}

fn parse_code(primary: &str) -> Option<Code> {
    match primary.to_ascii_lowercase().as_str() {
        "space" => Some(Code::Space),
        "a" => Some(Code::KeyA),
        "b" => Some(Code::KeyB),
        "c" => Some(Code::KeyC),
        "d" => Some(Code::KeyD),
        "e" => Some(Code::KeyE),
        "f" => Some(Code::KeyF),
        "g" => Some(Code::KeyG),
        "h" => Some(Code::KeyH),
        "i" => Some(Code::KeyI),
        "j" => Some(Code::KeyJ),
        "k" => Some(Code::KeyK),
        "l" => Some(Code::KeyL),
        "m" => Some(Code::KeyM),
        "n" => Some(Code::KeyN),
        "o" => Some(Code::KeyO),
        "p" => Some(Code::KeyP),
        "q" => Some(Code::KeyQ),
        "r" => Some(Code::KeyR),
        "s" => Some(Code::KeyS),
        "t" => Some(Code::KeyT),
        "u" => Some(Code::KeyU),
        "v" => Some(Code::KeyV),
        "w" => Some(Code::KeyW),
        "x" => Some(Code::KeyX),
        "y" => Some(Code::KeyY),
        "z" => Some(Code::KeyZ),
        "1" => Some(Code::Digit1),
        "2" => Some(Code::Digit2),
        "3" => Some(Code::Digit3),
        "4" => Some(Code::Digit4),
        "5" => Some(Code::Digit5),
        "6" => Some(Code::Digit6),
        "7" => Some(Code::Digit7),
        "8" => Some(Code::Digit8),
        "9" => Some(Code::Digit9),
        "0" => Some(Code::Digit0),
        "/" | "slash" => Some(Code::Slash),
        "." | "period" => Some(Code::Period),
        "," | "comma" => Some(Code::Comma),
        "leftshift" | "shiftleft" => Some(Code::ShiftLeft),
        "rightshift" | "shiftright" => Some(Code::ShiftRight),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_native_binding, parse_global_hotkey};
    use yap_scenes::shortcut_rules::ShortcutBinding;

    #[test]
    fn option_left_shift_is_native_not_global() {
        let binding = ShortcutBinding::new(vec!["Option".into()], "LeftShift");
        assert!(is_native_binding(&binding));
        assert!(parse_global_hotkey(&binding).is_none());
    }

    #[test]
    fn option_space_uses_global_hotkey() {
        let binding = ShortcutBinding::new(vec!["Option".into()], "Space");
        assert!(!is_native_binding(&binding));
        assert!(parse_global_hotkey(&binding).is_some());
    }

    #[test]
    fn parse_global_hotkey_skips_native_fn_left_shift() {
        let binding = ShortcutBinding::new(vec!["Fn".into()], "LeftShift");
        assert!(is_native_binding(&binding));
        assert!(parse_global_hotkey(&binding).is_none());
    }
}

#[cfg(target_os = "macos")]
mod macos_native {
    use super::{HotkeyEvent, HotkeyRole, HotkeyTriggerState, NativeRoleMap};
    use std::ffi::c_void;
    use std::sync::{Arc, Mutex};

    const KCG_EVENT_KEY_DOWN: u32 = 10;
    const KCG_EVENT_KEY_UP: u32 = 11;
    const KCG_EVENT_FLAGS_CHANGED: u32 = 12;
    const KCG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
    const KCG_EVENT_TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;
    const KCG_EVENT_FLAG_MASK_SECONDARY_FN: u64 = 0x0080_0000;
    const KCG_EVENT_FLAG_MASK_SHIFT: u64 = 0x0002_0000;
    const KCG_EVENT_FLAG_MASK_ALTERNATE: u64 = 0x0008_0000;
    const KEYCODE_SPACE: i64 = 49;

    struct TapContext {
        tap: *mut c_void,
        roles: Arc<Mutex<NativeRoleMap>>,
        on_event: Arc<dyn Fn(HotkeyEvent) + Send + Sync>,
        fn_down: bool,
        option_down: bool,
        active_role: Option<HotkeyRole>,
    }

    fn press_role(ctx: &mut TapContext, role: HotkeyRole) {
        if let Some(prev) = ctx.active_role.take() {
            (ctx.on_event)(HotkeyEvent {
                role: prev,
                state: HotkeyTriggerState::Released,
            });
        }
        ctx.active_role = Some(role);
        (ctx.on_event)(HotkeyEvent {
            role,
            state: HotkeyTriggerState::Pressed,
        });
    }

    fn release_active(ctx: &mut TapContext) {
        if let Some(role) = ctx.active_role.take() {
            (ctx.on_event)(HotkeyEvent {
                role,
                state: HotkeyTriggerState::Released,
            });
        }
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventTapCreate(
            tap: u32,
            place: u32,
            options: u32,
            events_of_interest: u64,
            callback: extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> *mut c_void,
            user_info: *mut c_void,
        ) -> *mut c_void;
        fn CGEventTapEnable(tap: *mut c_void, enable: bool);
        fn CGEventGetFlags(event: *mut c_void) -> u64;
        fn CGEventGetIntegerValueField(event: *mut c_void, field: u32) -> i64;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFMachPortCreateRunLoopSource(
            allocator: *const c_void,
            port: *mut c_void,
            order: isize,
        ) -> *mut c_void;
        fn CFRunLoopGetCurrent() -> *mut c_void;
        fn CFRunLoopAddSource(rl: *mut c_void, source: *mut c_void, mode: *const c_void);
        fn CFRunLoopRun();
        static kCFRunLoopCommonModes: *const c_void;
    }

    extern "C" fn tap_callback(
        _proxy: *mut c_void,
        event_type: u32,
        event: *mut c_void,
        user_info: *mut c_void,
    ) -> *mut c_void {
        if user_info.is_null() || event.is_null() {
            return event;
        }
        // SAFETY: `user_info` is the `Box<TapContext>` pointer passed to
        // `CGEventTapCreate` and lives until the run-loop thread exits. Null was
        // checked above; exclusive access is guaranteed by the serial CFRunLoop.
        let ctx = unsafe { &mut *(user_info as *mut TapContext) };
        if event_type == KCG_EVENT_TAP_DISABLED_BY_TIMEOUT
            || event_type == KCG_EVENT_TAP_DISABLED_BY_USER_INPUT
        {
            if !ctx.tap.is_null() {
                // SAFETY: `ctx.tap` is a live CGEventTap created in `start_fn_tap`.
                unsafe { CGEventTapEnable(ctx.tap, true) };
            }
            return event;
        }
        // SAFETY: `event` is a non-null CGEvent owned by the tap callback for this call.
        let flags = unsafe { CGEventGetFlags(event) };
        let fn_now = (flags & KCG_EVENT_FLAG_MASK_SECONDARY_FN) != 0;
        let shift_now = (flags & KCG_EVENT_FLAG_MASK_SHIFT) != 0;
        let option_now = (flags & KCG_EVENT_FLAG_MASK_ALTERNATE) != 0;
        let roles = crate::error::recover_mutex(&ctx.roles, "native_roles").clone();

        match event_type {
            KCG_EVENT_FLAGS_CHANGED => {
                if fn_now && !ctx.fn_down {
                    ctx.fn_down = true;
                    if let Some(role) = roles.fn_only {
                        press_role(ctx, role);
                    } else if shift_now {
                        if let Some(role) = roles.fn_left_shift {
                            press_role(ctx, role);
                        }
                    }
                } else if ctx.fn_down && shift_now {
                    if let Some(role) = roles.fn_left_shift {
                        if ctx.active_role != Some(role) {
                            press_role(ctx, role);
                        }
                    }
                } else if !fn_now && ctx.fn_down {
                    ctx.fn_down = false;
                    if ctx.active_role == roles.fn_only
                        || ctx.active_role == roles.fn_space
                        || ctx.active_role == roles.fn_left_shift
                    {
                        release_active(ctx);
                    }
                }

                if option_now && !ctx.option_down {
                    ctx.option_down = true;
                    if shift_now {
                        if let Some(role) = roles.option_left_shift {
                            press_role(ctx, role);
                        }
                    }
                } else if ctx.option_down && shift_now {
                    if let Some(role) = roles.option_left_shift {
                        if ctx.active_role != Some(role) {
                            press_role(ctx, role);
                        }
                    }
                } else if !option_now && ctx.option_down {
                    ctx.option_down = false;
                    if ctx.active_role == roles.option_left_shift {
                        release_active(ctx);
                    }
                }
            }
            KCG_EVENT_KEY_DOWN if ctx.fn_down => {
                // SAFETY: `event` is valid for the duration of this callback; field 9 is keycode.
                let keycode = unsafe { CGEventGetIntegerValueField(event, 9) };
                if keycode == KEYCODE_SPACE {
                    if let Some(role) = roles.fn_space {
                        press_role(ctx, role);
                    }
                }
            }
            KCG_EVENT_KEY_UP if ctx.fn_down => {
                // SAFETY: `event` is valid for the duration of this callback; field 9 is keycode.
                let keycode = unsafe { CGEventGetIntegerValueField(event, 9) };
                if keycode == KEYCODE_SPACE && ctx.active_role == roles.fn_space {
                    release_active(ctx);
                }
            }
            _ => {}
        }

        event
    }

    pub fn start_fn_tap(
        roles: Arc<Mutex<NativeRoleMap>>,
        on_event: Arc<dyn Fn(HotkeyEvent) + Send + Sync>,
    ) -> Result<(), String> {
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let mask = (1u64 << KCG_EVENT_KEY_DOWN)
                | (1u64 << KCG_EVENT_KEY_UP)
                | (1u64 << KCG_EVENT_FLAGS_CHANGED);
            let ctx = Box::new(TapContext {
                tap: std::ptr::null_mut(),
                roles,
                on_event,
                fn_down: false,
                option_down: false,
                active_role: None,
            });
            let ctx_ptr = Box::into_raw(ctx);
            // SAFETY: `tap_callback` + `ctx_ptr` stay valid for the lifetime of the
            // CFRunLoop on this thread. Ownership of `ctx_ptr` is only reclaimed if
            // tap creation fails (below) or when the process exits with the thread.
            let tap =
                unsafe { CGEventTapCreate(1, 0, 1, mask, tap_callback, ctx_ptr as *mut c_void) };
            if tap.is_null() {
                // SAFETY: tap creation failed, so the callback never ran; reclaim the box.
                unsafe {
                    drop(Box::from_raw(ctx_ptr));
                }
                let detail = crate::permissions::native_hotkey_permission_issue().unwrap_or(
                    "macOS Fn hotkey tap could not be created (check Input Monitoring permission)",
                );
                let _ = tx.send(Err(detail.to_string()));
                return;
            }
            // SAFETY: `ctx_ptr` and `tap` are non-null and exclusively owned by this thread.
            // Run-loop APIs are called on the thread that created the tap.
            unsafe {
                (*ctx_ptr).tap = tap;
                let source = CFMachPortCreateRunLoopSource(std::ptr::null(), tap, 0);
                let rl = CFRunLoopGetCurrent();
                CFRunLoopAddSource(rl, source, kCFRunLoopCommonModes);
                CGEventTapEnable(tap, true);
                let _ = tx.send(Ok(()));
                CFRunLoopRun();
            }
        });

        rx.recv_timeout(std::time::Duration::from_secs(2))
            .unwrap_or_else(|_| Err("Timed out starting Fn hotkey tap".to_string()))
    }
}
