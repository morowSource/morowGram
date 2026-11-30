//! Badge classification and profile-tag synchronization for morowGram.
//!
//! Users who opt into displaying a morowGram badge carry the visible badge symbol
//! `🅜` (U+1F15C) in their Telegram `last_name`, while developer and supporter
//! accounts receive distinct badges based on Telegram ID.

/// Visible badge symbol marker stored in `last_name` to identify morowGram users.
pub const MOROW_BADGE_CHAR: char = '🅜'; // U+1F15C

/// Legacy invisible zero-width space marker, cleaned up during tag synchronization.
pub const LEGACY_MOROW_TAG: char = '\u{200B}';

/// Badge classification: no badge shown.
pub const BADGE_NONE: u8 = 0;

/// Badge classification: standard morowGram user arrow badge.
pub const BADGE_USER_ARROW: u8 = 1;

/// Badge classification: official morowGram developer circle-arrow badge.
pub const BADGE_DEV_CIRCLE_ARROW: u8 = 2;

/// Checks whether the given Telegram ID belongs to a morowGram developer.
pub fn is_dev_id(id: i64) -> bool {
    let raw = normalize_peer_id(id);
    raw == 5801834070 || raw == 4468570106
}

/// Checks whether the given Telegram ID belongs to a supporter ("Поддержали разработку morow").
pub fn is_supporter_id(id: i64) -> bool {
    let raw = normalize_peer_id(id);
    raw == 9030835051 || raw == 3177857507
}

/// Checks whether the given Telegram ID is in the official list (dev or supporter).
pub fn is_official_id(id: i64) -> bool {
    is_dev_id(id) || is_supporter_id(id)
}

/// Normalizes channel/supergroup negative IDs (-100xxxxxxx) to raw absolute IDs.
pub fn normalize_peer_id(id: i64) -> i64 {
    let abs_id = id.abs();
    // Channels/supergroups often have -100xxxxxxxxxx format
    if id < 0 && abs_id >= 1_000_000_000_000 {
        let s = abs_id.to_string();
        if let Some(stripped) = s.strip_prefix("100") {
            if let Ok(parsed) = stripped.parse::<i64>() {
                return parsed;
            }
        }
    }
    abs_id
}

/// Classifies which badge should be rendered for an entity.
///
/// Parameters:
/// - `id`: Telegram peer / user / chat ID.
/// - `last_name`: Telegram last name.
/// - `show_badges`: global setting flag.
/// - `force_user_badge`: setting to force user badge even for official/dev accounts.
pub fn classify_badge_by_id(
    id: i64,
    last_name: &str,
    show_badges: bool,
    force_user_badge: bool,
) -> u8 {
    if !show_badges {
        return BADGE_NONE;
    }

    if is_official_id(id) {
        if force_user_badge {
            return BADGE_USER_ARROW;
        }
        return BADGE_DEV_CIRCLE_ARROW;
    }

    if last_name.contains(MOROW_BADGE_CHAR) {
        return BADGE_USER_ARROW;
    }

    BADGE_NONE
}

/// Backward compatibility classification without ID.
pub fn classify_badge(username: &str, last_name: &str, show_badges: bool) -> u8 {
    if !show_badges {
        return BADGE_NONE;
    }

    if last_name.contains(MOROW_BADGE_CHAR) {
        return BADGE_USER_ARROW;
    }

    BADGE_NONE
}

/// Computes an updated `last_name` to synchronize the user's badge tag state.
///
/// - Strips any legacy `\u{200B}` characters.
/// - When `hide_my_badge` is `true`, strips all occurrences of [`MOROW_BADGE_CHAR`].
/// - When `hide_my_badge` is `false`, appends [`MOROW_BADGE_CHAR`] if absent and character limit permits.
pub fn sync_last_name_tag(last_name: &str, hide_my_badge: bool, max_len: usize) -> Option<String> {
    let has_legacy = last_name.contains(LEGACY_MOROW_TAG);
    let has_badge = last_name.contains(MOROW_BADGE_CHAR);

    if hide_my_badge {
        if !has_badge && !has_legacy {
            return None;
        }
        let stripped: String = last_name
            .chars()
            .filter(|&c| c != MOROW_BADGE_CHAR && c != LEGACY_MOROW_TAG)
            .collect();
        return Some(stripped);
    }

    if has_badge && !has_legacy {
        return None;
    }

    // Clean legacy tags if present first
    let base: String = if has_legacy {
        last_name.chars().filter(|&c| c != LEGACY_MOROW_TAG).collect()
    } else {
        last_name.to_string()
    };

    if base.contains(MOROW_BADGE_CHAR) {
        return Some(base);
    }

    if base.chars().count() >= max_len {
        return if has_legacy { Some(base) } else { None };
    }

    let mut updated = String::with_capacity(base.len() + MOROW_BADGE_CHAR.len_utf8());
    updated.push_str(&base);
    updated.push(MOROW_BADGE_CHAR);
    Some(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn morow_badge_char_is_squared_m() {
        assert_eq!(MOROW_BADGE_CHAR, '🅜');
        assert_eq!(MOROW_BADGE_CHAR as u32, 0x1F15C);
    }

    #[test]
    fn test_normalize_peer_id() {
        assert_eq!(normalize_peer_id(5801834070), 5801834070);
        assert_eq!(normalize_peer_id(-1004468570106), 4468570106);
        assert_eq!(normalize_peer_id(4468570106), 4468570106);
        assert_eq!(normalize_peer_id(-1003177857507), 3177857507);
        assert_eq!(normalize_peer_id(3177857507), 3177857507);
        assert_eq!(normalize_peer_id(9030835051), 9030835051);
    }

    #[test]
    fn test_is_dev_and_supporter() {
        assert!(is_dev_id(5801834070));
        assert!(is_dev_id(-1004468570106));
        assert!(is_dev_id(4468570106));

        assert!(is_supporter_id(9030835051));
        assert!(is_supporter_id(-1003177857507));
        assert!(is_supporter_id(3177857507));

        assert!(!is_dev_id(12345));
        assert!(!is_supporter_id(12345));
    }

    #[test]
    fn classify_badge_respects_show_badges_flag() {
        assert_eq!(
            classify_badge_by_id(5801834070, "", false, false),
            BADGE_NONE
        );
        assert_eq!(
            classify_badge_by_id(123, "Doe🅜", false, false),
            BADGE_NONE
        );
    }

    #[test]
    fn classify_badge_identifies_dev_and_supporters() {
        assert_eq!(
            classify_badge_by_id(5801834070, "", true, false),
            BADGE_DEV_CIRCLE_ARROW
        );
        assert_eq!(
            classify_badge_by_id(-1004468570106, "", true, false),
            BADGE_DEV_CIRCLE_ARROW
        );
        assert_eq!(
            classify_badge_by_id(9030835051, "", true, false),
            BADGE_DEV_CIRCLE_ARROW
        );
        assert_eq!(
            classify_badge_by_id(-1003177857507, "", true, false),
            BADGE_DEV_CIRCLE_ARROW
        );
    }

    #[test]
    fn classify_badge_force_user_badge_changes_dev_to_user() {
        assert_eq!(
            classify_badge_by_id(5801834070, "", true, true),
            BADGE_USER_ARROW
        );
        assert_eq!(
            classify_badge_by_id(-1004468570106, "", true, true),
            BADGE_USER_ARROW
        );
    }

    #[test]
    fn classify_badge_identifies_user_arrow_from_last_name() {
        assert_eq!(
            classify_badge_by_id(12345, "🅜", true, false),
            BADGE_USER_ARROW
        );
        assert_eq!(
            classify_badge_by_id(12345, "Smith🅜", true, false),
            BADGE_USER_ARROW
        );
    }

    #[test]
    fn sync_last_name_tag_appends_and_cleans_legacy() {
        assert_eq!(
            sync_last_name_tag("Smith\u{200B}", false, 64),
            Some("Smith🅜".to_string())
        );
        assert_eq!(
            sync_last_name_tag("Smith", false, 64),
            Some("Smith🅜".to_string())
        );
        assert_eq!(
            sync_last_name_tag("Smith🅜", false, 64),
            None
        );
        assert_eq!(
            sync_last_name_tag("Smith🅜", true, 64),
            Some("Smith".to_string())
        );
        assert_eq!(
            sync_last_name_tag("Smith\u{200B}", true, 64),
            Some("Smith".to_string())
        );
    }
}
