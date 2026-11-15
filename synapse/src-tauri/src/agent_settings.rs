//! Windows Settings helpers for the assistant. Pure: the allowlist of pages it
//! may open directly, and the text-size arithmetic.

pub const TEXT_SIZE_PAGE: &str = "text size";
pub const TEXT_SIZE_MIN: u32 = 100;
pub const TEXT_SIZE_MAX: u32 = 225;

/// Everyday pages only. Security, accounts, update and recovery pages are
/// deliberately absent: the assistant may not jump straight to them.
const PAGES: [(&str, &str); 11] = [
    ("display", "ms-settings:display"),
    (TEXT_SIZE_PAGE, "ms-settings:easeofaccess-display"),
    ("sound", "ms-settings:sound"),
    ("bluetooth", "ms-settings:bluetooth"),
    ("wifi", "ms-settings:network-wifi"),
    ("personalization", "ms-settings:personalization"),
    ("mouse", "ms-settings:mousetouchpad"),
    ("keyboard", "ms-settings:keyboard"),
    ("date and time", "ms-settings:dateandtime"),
    ("default apps", "ms-settings:defaultapps"),
    ("power", "ms-settings:powersleep"),
];

pub fn settings_uri(page: &str) -> Option<&'static str> {
    let page = page.trim().to_lowercase();
    PAGES.iter().find(|(name, _)| *name == page).map(|(_, uri)| *uri)
}

pub fn pages() -> Vec<&'static str> {
    PAGES.iter().map(|(name, _)| *name).collect()
}

/// Returns the target text size and whether it had to be clamped.
pub fn text_size_target(current: u32, percent: Option<u32>, delta: Option<i32>) -> Result<(u32, bool), String> {
    let wanted = match (percent, delta) {
        (Some(percent), None) => i64::from(percent),
        (None, Some(delta)) => i64::from(current) + i64::from(delta),
        _ => return Err("Give either a target percent or a change, not both.".into()),
    };
    let target = wanted.clamp(i64::from(TEXT_SIZE_MIN), i64::from(TEXT_SIZE_MAX));
    Ok((target as u32, target != wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_maps_known_pages_only() {
        assert_eq!(settings_uri("Text Size "), Some("ms-settings:easeofaccess-display"));
        assert_eq!(settings_uri("display"), Some("ms-settings:display"));
        for blocked in ["windows update", "accounts", "privacy", "ms-settings:windowsupdate", ""] {
            assert_eq!(settings_uri(blocked), None, "{blocked}");
        }
        assert_eq!(pages().len(), 11);
        for page in pages() {
            assert!(settings_uri(page).unwrap().starts_with("ms-settings:"), "{page}");
        }
    }

    #[test]
    fn text_size_delta_and_percent() {
        assert_eq!(text_size_target(100, None, Some(20)), Ok((120, false)));
        assert_eq!(text_size_target(100, Some(150), None), Ok((150, false)));
        assert_eq!(text_size_target(140, None, Some(-20)), Ok((120, false)));
    }

    #[test]
    fn text_size_clamps_and_reports() {
        assert_eq!(text_size_target(220, None, Some(20)), Ok((225, true)));
        assert_eq!(text_size_target(225, None, Some(20)), Ok((225, true)));
        assert_eq!(text_size_target(110, None, Some(-40)), Ok((100, true)));
        assert_eq!(text_size_target(100, Some(400), None), Ok((225, true)));
        assert_eq!(text_size_target(100, Some(50), None), Ok((100, true)));
    }

    #[test]
    fn text_size_requires_exactly_one() {
        assert!(text_size_target(100, None, None).is_err());
        assert!(text_size_target(100, Some(120), Some(20)).is_err());
    }
}
