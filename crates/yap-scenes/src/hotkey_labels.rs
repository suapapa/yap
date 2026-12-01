pub fn key_label(part: &str) -> String {
    match part {
        "Command" | "Cmd" => "⌘".to_string(),
        "Control" => "Ctrl".to_string(),
        "Option" => "⌥".to_string(),
        _ => {
            if let Some(num) = part.strip_prefix("MouseButton") {
                if !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) {
                    return format!("Mouse {num}");
                }
            }
            for prefix in ["Left", "Right"] {
                if let Some(rest) = part.strip_prefix(prefix) {
                    if rest.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                        return format!("{prefix} {rest}");
                    }
                }
            }
            part.to_string()
        }
    }
}

pub fn hotkey_parts(hotkey: &str) -> Vec<String> {
    hotkey
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(key_label)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_macos_modifiers_and_sided_keys() {
        assert_eq!(hotkey_parts("Fn+LeftShift"), vec!["Fn", "Left Shift"]);
        assert_eq!(
            hotkey_parts("Command+Option+Space"),
            vec!["⌘", "⌥", "Space"]
        );
    }
}
