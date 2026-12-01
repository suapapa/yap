//! macOS TCC helpers for Accessibility and Input Monitoring.
//!
//! Accessibility (`AXIsProcessTrusted`) is required to type/paste into other apps and to
//! capture selected text. Input Monitoring (`CGPreflightListenEventAccess`) is required for
//! the `CGEventTap` that powers `Fn` / `Fn+Space` / `Fn+LeftShift` hotkeys. These are separate
//! permissions — granting one does not imply the other.

pub fn is_accessibility_trusted() -> bool {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn AXIsProcessTrusted() -> u8;
        }
        // SAFETY: AXIsProcessTrusted is a pure process-local query with no pointer args.
        unsafe { AXIsProcessTrusted() != 0 }
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Returns whether this process may create a keyboard `CGEventTap`.
///
/// On non-macOS platforms this is always `true`.
pub fn is_input_monitoring_granted() -> bool {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGPreflightListenEventAccess() -> bool;
        }
        // SAFETY: CGPreflightListenEventAccess is a pure process-local query.
        unsafe { CGPreflightListenEventAccess() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

pub fn request_accessibility_permission() -> bool {
    #[cfg(target_os = "macos")]
    {
        if is_accessibility_trusted() {
            return true;
        }
        // Prompting via AXIsProcessTrustedWithOptions is what actually inserts Yap into the
        // Accessibility list; merely opening System Settings is not enough on recent macOS.
        let trusted_after_prompt = request_accessibility_permission_prompt();
        open_accessibility_settings();
        trusted_after_prompt || is_accessibility_trusted()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

pub fn request_input_monitoring_permission() -> bool {
    #[cfg(target_os = "macos")]
    {
        if is_input_monitoring_granted() {
            return true;
        }
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGRequestListenEventAccess() -> bool;
        }
        // SAFETY: CGRequestListenEventAccess shows the system prompt / updates TCC state.
        let granted = unsafe { CGRequestListenEventAccess() };
        open_input_monitoring_settings();
        granted || is_input_monitoring_granted()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

pub fn open_accessibility_settings() {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn();
    }
}

pub fn open_microphone_settings() {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
            .spawn();
    }
}

pub fn open_speech_recognition_settings() {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg(
                "x-apple.systempreferences:com.apple.preference.security?Privacy_SpeechRecognition",
            )
            .spawn();
    }
}

pub fn open_input_monitoring_settings() {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")
            .spawn();
    }
}

/// Describes which permission is blocking the native Fn event tap, if any.
pub fn native_hotkey_permission_issue() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    {
        if is_input_monitoring_granted() {
            None
        } else {
            Some(
                "Fn hotkeys need Input Monitoring permission (System Settings → Privacy & Security → Input Monitoring)",
            )
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

#[cfg(target_os = "macos")]
fn request_accessibility_permission_prompt() -> bool {
    use std::ffi::c_void;
    use std::ptr;

    type Boolean = u8;
    type CFDictionaryRef = *const c_void;
    type CFStringRef = *const c_void;
    type CFBooleanRef = *const c_void;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> Boolean;
        static kAXTrustedCheckOptionPrompt: CFStringRef;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFBooleanTrue: CFBooleanRef;
        fn CFDictionaryCreate(
            allocator: *const c_void,
            keys: *const *const c_void,
            values: *const *const c_void,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> CFDictionaryRef;
        fn CFRelease(cf: *const c_void);
    }

    // SAFETY: Builds a one-entry CFDictionary with the AX prompt option and releases it.
    // Both framework symbols are process-global constants; the dictionary owns no Rust memory.
    unsafe {
        let keys = [kAXTrustedCheckOptionPrompt];
        let values = [kCFBooleanTrue];
        let options = CFDictionaryCreate(
            ptr::null(),
            keys.as_ptr().cast(),
            values.as_ptr().cast(),
            1,
            ptr::null(),
            ptr::null(),
        );
        if options.is_null() {
            return false;
        }
        let trusted = AXIsProcessTrustedWithOptions(options) != 0;
        CFRelease(options);
        trusted
    }
}
