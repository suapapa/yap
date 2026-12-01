use crate::config::OutputMode;
use crate::error::AppError;
use crate::permissions::is_accessibility_trusted;

pub fn copy_to_clipboard(text: &str) -> Result<(), AppError> {
    let mut cb =
        arboard::Clipboard::new().map_err(|e| AppError::Output(format!("Clipboard error: {e}")))?;
    cb.set_text(text.to_string())
        .map_err(|e| AppError::Output(format!("Clipboard write error: {e}")))
}

pub fn read_clipboard() -> Option<String> {
    let mut cb = arboard::Clipboard::new().ok()?;
    cb.get_text().ok()
}

pub fn deliver_text(text: &str, mode: OutputMode) -> Result<&'static str, AppError> {
    if text.is_empty() {
        return Ok("empty");
    }
    match mode {
        OutputMode::CopyOnly => {
            copy_to_clipboard(text)?;
            Ok("copied")
        }
        OutputMode::ClipboardPaste => {
            if !is_accessibility_trusted() {
                copy_to_clipboard(text)?;
                return Ok("copied_fallback");
            }
            paste_via_clipboard(text)?;
            Ok("pasted")
        }
        OutputMode::AutoKeyboard => {
            if !is_accessibility_trusted() {
                copy_to_clipboard(text)?;
                return Ok("copied_fallback");
            }
            #[cfg(target_os = "macos")]
            {
                if type_unicode_macos(text).is_ok() {
                    return Ok("typed");
                }
            }
            paste_via_clipboard(text)?;
            Ok("pasted_fallback")
        }
    }
}

fn paste_via_clipboard(text: &str) -> Result<(), AppError> {
    let previous = read_clipboard();
    copy_to_clipboard(text)?;

    std::thread::sleep(std::time::Duration::from_millis(25));
    #[cfg(target_os = "macos")]
    send_macos_command_key(KVK_ANSI_V)?;

    #[cfg(not(target_os = "macos"))]
    {
        use enigo::{Direction, Enigo, Key, Keyboard, Settings};

        let mut enigo = Enigo::new(&Settings::default())
            .map_err(|e| AppError::Output(format!("Enigo init: {e}")))?;

        enigo
            .key(Key::Control, Direction::Press)
            .map_err(|e| AppError::Output(e.to_string()))?;
        enigo
            .key(Key::Unicode('v'), Direction::Click)
            .map_err(|e| AppError::Output(e.to_string()))?;
        enigo
            .key(Key::Control, Direction::Release)
            .map_err(|e| AppError::Output(e.to_string()))?;
    }

    if let Some(prev) = previous {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let _ = copy_to_clipboard(&prev);
        });
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub(crate) const KVK_ANSI_C: u16 = 0x08;
#[cfg(target_os = "macos")]
const KVK_ANSI_V: u16 = 0x09;

#[cfg(target_os = "macos")]
const KCG_HID_EVENT_TAP: u32 = 0;
#[cfg(target_os = "macos")]
const KCG_EVENT_SOURCE_STATE_PRIVATE: i32 = -1;
#[cfg(target_os = "macos")]
const KCG_EVENT_FLAG_MASK_COMMAND: u64 = 0x0010_0000;

#[cfg(target_os = "macos")]
mod macos_cg {
    use super::{
        AppError, KCG_EVENT_FLAG_MASK_COMMAND, KCG_EVENT_SOURCE_STATE_PRIVATE, KCG_HID_EVENT_TAP,
    };
    use std::ffi::c_void;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        pub(super) fn CGEventSourceCreate(state_id: i32) -> *const c_void;
        pub(super) fn CGEventCreateKeyboardEvent(
            source: *const c_void,
            virtual_key: u16,
            key_down: bool,
        ) -> *mut c_void;
        pub(super) fn CGEventKeyboardSetUnicodeString(
            event: *mut c_void,
            string_length: usize,
            unicode_string: *const u16,
        );
        pub(super) fn CGEventSetFlags(event: *mut c_void, flags: u64);
        pub(super) fn CGEventPost(tap: u32, event: *mut c_void);
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    pub(super) struct OwnedCf(*const c_void);

    impl OwnedCf {
        pub(super) fn new(ptr: *const c_void, context: &str) -> Result<Self, AppError> {
            if ptr.is_null() {
                Err(AppError::Output(format!("{context} failed")))
            } else {
                Ok(Self(ptr))
            }
        }

        pub(super) fn as_ptr(&self) -> *const c_void {
            self.0
        }

        pub(super) fn as_mut(&self) -> *mut c_void {
            self.0.cast_mut()
        }
    }

    impl Drop for OwnedCf {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) };
            }
        }
    }

    pub(super) fn create_command_key_pair(
        virtual_key: u16,
    ) -> Result<(OwnedCf, OwnedCf), AppError> {
        let source = OwnedCf::new(
            unsafe { CGEventSourceCreate(KCG_EVENT_SOURCE_STATE_PRIVATE) },
            "CGEventSourceCreate",
        )?;
        let down = OwnedCf::new(
            unsafe { CGEventCreateKeyboardEvent(source.0, virtual_key, true) },
            "CGEventCreateKeyboardEvent(down)",
        )?;
        let up = OwnedCf::new(
            unsafe { CGEventCreateKeyboardEvent(source.0, virtual_key, false) },
            "CGEventCreateKeyboardEvent(up)",
        )?;
        unsafe {
            CGEventSetFlags(down.as_mut(), KCG_EVENT_FLAG_MASK_COMMAND);
            CGEventSetFlags(up.as_mut(), KCG_EVENT_FLAG_MASK_COMMAND);
        }
        Ok((down, up))
    }

    pub(super) fn send_command_key(virtual_key: u16) -> Result<(), AppError> {
        let (down, up) = create_command_key_pair(virtual_key)?;
        unsafe { CGEventPost(KCG_HID_EVENT_TAP, down.as_mut()) };
        std::thread::sleep(std::time::Duration::from_millis(5));
        unsafe { CGEventPost(KCG_HID_EVENT_TAP, up.as_mut()) };
        Ok(())
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn send_macos_command_key(virtual_key: u16) -> Result<(), AppError> {
    macos_cg::send_command_key(virtual_key)
}

fn utf16_chunks(text: &str) -> Vec<Vec<u16>> {
    const MAX_UNITS: usize = 20;
    let mut chunks = Vec::new();
    let mut current = Vec::new();
    for ch in text.chars() {
        let mut buf = [0u16; 2];
        let units = ch.encode_utf16(&mut buf);
        if !current.is_empty() && current.len() + units.len() > MAX_UNITS {
            chunks.push(std::mem::take(&mut current));
        }
        current.extend_from_slice(units);
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

#[cfg(target_os = "macos")]
fn type_unicode_macos(text: &str) -> Result<(), AppError> {
    use macos_cg::{
        CGEventCreateKeyboardEvent, CGEventKeyboardSetUnicodeString, CGEventPost, CGEventSetFlags,
        CGEventSourceCreate, OwnedCf,
    };

    if text.is_empty() {
        return Ok(());
    }

    let source = OwnedCf::new(
        unsafe { CGEventSourceCreate(KCG_EVENT_SOURCE_STATE_PRIVATE) },
        "CGEventSourceCreate",
    )?;

    for chunk in utf16_chunks(text) {
        let down = OwnedCf::new(
            unsafe { CGEventCreateKeyboardEvent(source.as_ptr(), 0, true) },
            "CGEventCreateKeyboardEvent(down)",
        )?;
        let up = OwnedCf::new(
            unsafe { CGEventCreateKeyboardEvent(source.as_ptr(), 0, false) },
            "CGEventCreateKeyboardEvent(up)",
        )?;
        unsafe {
            CGEventKeyboardSetUnicodeString(down.as_mut(), chunk.len(), chunk.as_ptr());
            CGEventSetFlags(down.as_mut(), 0);
            CGEventPost(KCG_HID_EVENT_TAP, down.as_mut());

            CGEventKeyboardSetUnicodeString(up.as_mut(), chunk.len(), chunk.as_ptr());
            CGEventSetFlags(up.as_mut(), 0);
            CGEventPost(KCG_HID_EVENT_TAP, up.as_mut());
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_chunks_preserve_surrogate_pairs_and_limit() {
        let text = format!("{}😀테스트", "a".repeat(19));
        let chunks = utf16_chunks(&text);
        assert!(chunks.iter().all(|c| c.len() <= 20));
        let roundtrip: String = chunks
            .iter()
            .map(|c| String::from_utf16(c).expect("valid utf16 chunk"))
            .collect();
        assert_eq!(roundtrip, text);
        assert!(utf16_chunks("").is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn command_key_events_build_on_background_thread() {
        let handle = std::thread::spawn(|| {
            macos_cg::create_command_key_pair(KVK_ANSI_C)?;
            macos_cg::create_command_key_pair(KVK_ANSI_V)?;
            Ok::<(), AppError>(())
        });
        handle
            .join()
            .expect("background thread should not panic or hit HIToolbox assert")
            .expect("CGEvent creation should succeed");
    }
}
