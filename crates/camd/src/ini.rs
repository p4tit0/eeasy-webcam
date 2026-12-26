pub fn get<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let (start, end) = locate(text, section, key)?;
    Some(&text[start..end])
}

/// Replaces an existing value only; missing keys are never invented.
pub fn set(text: &str, section: &str, key: &str, value: &str) -> Option<String> {
    let (start, end) = locate(text, section, key)?;
    Some(format!("{}{value}{}", &text[..start], &text[end..]))
}

fn locate(text: &str, section: &str, key: &str) -> Option<(usize, usize)> {
    let mut current = "";
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            current = name;
        } else if current == section && !trimmed.starts_with('#') {
            if let Some((name, value)) = line.split_once('=') {
                if name.trim() == key {
                    let value = value.trim();
                    let start = offset + name.len() + 1 + line[name.len() + 1..].find(value)?;
                    return Some((start, start + value.len()));
                }
            }
        }
        offset += line.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "[svc]\n# gesture_det_en = 1\ngesture_det_en = 1\ntrack_enable = 1\n\n[led]\nled_enable = 1\n";

    #[test]
    fn set_keeps_other_lines() {
        let changed = set(TEXT, "svc", "gesture_det_en", "0").unwrap();
        assert_eq!(changed, TEXT.replace("\ngesture_det_en = 1", "\ngesture_det_en = 0"));
        assert_eq!(get(&changed, "svc", "gesture_det_en"), Some("0"));
    }

    #[test]
    fn set_ignores_missing_key() {
        assert_eq!(set(TEXT, "svc", "led_enable", "0"), None);
        assert_eq!(get(TEXT, "focus", "focus_enable"), None);
    }
}
