use crate::output::{copy_to_clipboard, read_clipboard};
use crate::permissions::is_accessibility_trusted;

pub fn capture_selected_text() -> Option<String> {
    if !is_accessibility_trusted() {
        return None;
    }

    let mut cb = arboard::Clipboard::new().ok()?;
    let previous = cb.get_text().ok();
    // Skip clipboard-sentinel capture if the clipboard currently holds non-text content (e.g., an image).
    if previous.is_none() && cb.get_image().is_ok() {
        return None;
    }

    let sentinel = format!("__yap_sel_{}__", uuid::Uuid::new_v4());
    copy_to_clipboard(&sentinel).ok()?;

    #[cfg(target_os = "macos")]
    {
        if crate::output::send_macos_command_key(crate::output::KVK_ANSI_C).is_err() {
            restore_or_clear_clipboard(&mut cb, previous.as_deref(), &sentinel);
            return None;
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        use enigo::{Direction, Enigo, Key, Keyboard, Settings};

        let Ok(mut enigo) = Enigo::new(&Settings::default()) else {
            restore_or_clear_clipboard(&mut cb, previous.as_deref(), &sentinel);
            return None;
        };
        let _ = enigo.key(Key::Control, Direction::Press);
        let _ = enigo.key(Key::Unicode('c'), Direction::Click);
        let _ = enigo.key(Key::Control, Direction::Release);
    }

    std::thread::sleep(std::time::Duration::from_millis(65));
    let copied = read_clipboard();

    restore_or_clear_clipboard(&mut cb, previous.as_deref(), &sentinel);

    match copied {
        Some(text) if text != sentinel && !text.trim().is_empty() => Some(text),
        _ => None,
    }
}

fn restore_or_clear_clipboard(cb: &mut arboard::Clipboard, previous: Option<&str>, sentinel: &str) {
    if let Some(prev) = previous {
        let _ = copy_to_clipboard(prev);
    } else if read_clipboard().as_deref() == Some(sentinel) {
        let _ = cb.clear();
    }
}
