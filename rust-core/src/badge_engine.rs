//! Badge classification and invisible profile-tag synchronization for morowGram.
//!
//! Users who opt into displaying a morowGram badge carry an invisible
//! zero-width space (`MOROW_TAG`) in their Telegram `last_name`, while
//! official developer accounts receive a distinct developer badge regardless
//! of their `last_name` contents.

/// Invisible zero-width space marker stored in `last_name` to identify morowGram users.
pub const MOROW_TAG: char = '\u{200B}';

/// Badge classification: no badge shown.
pub const BADGE_NONE: u8 = 0;

/// Badge classification: standard morowGram user arrow badge.
pub const BADGE_USER_ARROW: u8 = 1;

/// Badge classification: official morowGram developer circle-arrow badge.
pub const BADGE_DEV_CIRCLE_ARROW: u8 = 2;

/// Classifies which badge should be rendered for a user.
///
/// Returns:
/// - `0` (`BADGE_NONE`) if `show_badges` is `false` or the user matches no badge rule.
/// - `2` (`BADGE_DEV_CIRCLE_ARROW`) if `username` (trimmed, without leading `@`, ASCII
///   case-insensitive) is `"meedow"` or `"morowgram"`.
/// - `1` (`BADGE_USER_ARROW`) if `last_name` contains [`MOROW_TAG`].
pub fn classify_badge(username: &str, last_name: &str, show_badges: bool) -> u8 {
    if !show_badges {
        return BADGE_NONE;
    }

    let normalized_username = username.trim().trim_start_matches('@');
    if normalized_username.eq_ignore_ascii_case("meeedow")
        || normalized_username.eq_ignore_ascii_case("meedow")
        || normalized_username.eq_ignore_ascii_case("morowgram")
    {
        return BADGE_DEV_CIRCLE_ARROW;
    }

    if last_name.contains(MOROW_TAG) {
        return BADGE_USER_ARROW;
    }

    BADGE_NONE
}

/// Computes an updated `last_name` to synchronize the user's [`MOROW_TAG`] state.
///
/// - When `hide_my_badge` is `true`, strips all occurrences of [`MOROW_TAG`] if any
///   are present, returning `Some(stripped)` or `None` if already clean.
/// - When `hide_my_badge` is `false`, appends [`MOROW_TAG`] if absent and the resulting
///   character count does not exceed `max_len`, returning `Some(updated)` or `None` if
///   the tag is already present or `max_len` would be exceeded.
pub fn sync_last_name_tag(last_name: &str, hide_my_badge: bool, max_len: usize) -> Option<String> {
    if hide_my_badge {
        if !last_name.contains(MOROW_TAG) {
            return None;
        }
        let stripped: String = last_name.chars().filter(|&c| c != MOROW_TAG).collect();
        return Some(stripped);
    }

    if last_name.contains(MOROW_TAG) {
        return None;
    }

    if last_name.chars().count() >= max_len {
        return None;
    }

    let mut updated = String::with_capacity(last_name.len() + MOROW_TAG.len_utf8());
    updated.push_str(last_name);
    updated.push(MOROW_TAG);
    Some(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn morow_tag_is_zero_width_space() {
        assert_eq!(MOROW_TAG, '\u{200B}');
        assert_eq!(MOROW_TAG.len_utf8(), 3);
    }

    #[test]
    fn classify_badge_respects_show_badges_flag() {
        assert_eq!(classify_badge("meedow", "Smith\u{200B}", false), BADGE_NONE);
        assert_eq!(
            classify_badge("@morowgram", "\u{200B}", false),
            BADGE_NONE
        );
        assert_eq!(classify_badge("alice", "Doe\u{200B}", false), BADGE_NONE);
        assert_eq!(classify_badge("", "", false), BADGE_NONE);
    }

    #[test]
    fn classify_badge_identifies_dev_usernames() {
        assert_eq!(classify_badge("meeedow", "", true), BADGE_DEV_CIRCLE_ARROW);
        assert_eq!(classify_badge("@meeedow", "", true), BADGE_DEV_CIRCLE_ARROW);
        assert_eq!(classify_badge("meedow", "", true), BADGE_DEV_CIRCLE_ARROW);
        assert_eq!(classify_badge("@meedow", "", true), BADGE_DEV_CIRCLE_ARROW);
        assert_eq!(classify_badge("Meedow", "", true), BADGE_DEV_CIRCLE_ARROW);
        assert_eq!(
            classify_badge("  @MEEDOW  ", "", true),
            BADGE_DEV_CIRCLE_ARROW
        );

        assert_eq!(
            classify_badge("morowgram", "", true),
            BADGE_DEV_CIRCLE_ARROW
        );
        assert_eq!(
            classify_badge("@MorowGram", "", true),
            BADGE_DEV_CIRCLE_ARROW
        );
        assert_eq!(
            classify_badge("@@morowgram", "", true),
            BADGE_DEV_CIRCLE_ARROW
        );
    }

    #[test]
    fn classify_badge_dev_takes_precedence_over_user_tag() {
        assert_eq!(
            classify_badge("@meedow", "Dev\u{200B}", true),
            BADGE_DEV_CIRCLE_ARROW
        );
        assert_eq!(
            classify_badge("morowgram", "\u{200B}", true),
            BADGE_DEV_CIRCLE_ARROW
        );
    }

    #[test]
    fn classify_badge_identifies_user_arrow_from_last_name() {
        assert_eq!(classify_badge("alice", "\u{200B}", true), BADGE_USER_ARROW);
        assert_eq!(
            classify_badge("@bob", "Smith\u{200B}", true),
            BADGE_USER_ARROW
        );
        assert_eq!(
            classify_badge("", "\u{200B}Middle", true),
            BADGE_USER_ARROW
        );
    }

    #[test]
    fn classify_badge_returns_none_for_regular_users_without_tag() {
        assert_eq!(classify_badge("alice", "Smith", true), BADGE_NONE);
        assert_eq!(classify_badge("@meedow_fan", "Smith", true), BADGE_NONE);
        assert_eq!(classify_badge("morowgram_bot", "", true), BADGE_NONE);
        assert_eq!(classify_badge("", "", true), BADGE_NONE);
    }

    #[test]
    fn sync_last_name_tag_strips_all_tags_when_hidden() {
        assert_eq!(
            sync_last_name_tag("Doe\u{200B}", true, 64),
            Some("Doe".to_string())
        );
        assert_eq!(
            sync_last_name_tag("\u{200B}Doe\u{200B}\u{200B}", true, 64),
            Some("Doe".to_string())
        );
        assert_eq!(
            sync_last_name_tag("\u{200B}", true, 64),
            Some(String::new())
        );
        // Strips even if original string was longer than max_len
        assert_eq!(
            sync_last_name_tag("Toolong\u{200B}", true, 4),
            Some("Toolong".to_string())
        );
    }

    #[test]
    fn sync_last_name_tag_returns_none_when_hidden_and_already_clean() {
        assert_eq!(sync_last_name_tag("Doe", true, 64), None);
        assert_eq!(sync_last_name_tag("", true, 64), None);
        assert_eq!(sync_last_name_tag("Doe", true, 0), None);
    }

    #[test]
    fn sync_last_name_tag_appends_tag_when_shown_and_within_limit() {
        assert_eq!(
            sync_last_name_tag("", false, 64),
            Some("\u{200B}".to_string())
        );
        assert_eq!(
            sync_last_name_tag("", false, 1),
            Some("\u{200B}".to_string())
        );
        assert_eq!(
            sync_last_name_tag("Doe", false, 4),
            Some("Doe\u{200B}".to_string())
        );
        // Unicode char count (not byte length): "Привет" is 6 chars, 12 UTF-8 bytes
        assert_eq!(
            sync_last_name_tag("Привет", false, 7),
            Some("Привет\u{200B}".to_string())
        );
        // Emoji is 1 char, 4 UTF-8 bytes
        assert_eq!(
            sync_last_name_tag("🔥", false, 2),
            Some("🔥\u{200B}".to_string())
        );
    }

    #[test]
    fn sync_last_name_tag_returns_none_when_already_present() {
        assert_eq!(sync_last_name_tag("Doe\u{200B}", false, 64), None);
        assert_eq!(sync_last_name_tag("\u{200B}", false, 64), None);
        assert_eq!(sync_last_name_tag("\u{200B}Doe", false, 64), None);
        // Already present even when at or above max_len
        assert_eq!(sync_last_name_tag("Doe\u{200B}", false, 4), None);
        assert_eq!(sync_last_name_tag("Doe\u{200B}", false, 2), None);
    }

    #[test]
    fn sync_last_name_tag_returns_none_when_max_len_exceeded() {
        assert_eq!(sync_last_name_tag("", false, 0), None);
        assert_eq!(sync_last_name_tag("Doe", false, 3), None);
        assert_eq!(sync_last_name_tag("Doe", false, 2), None);
        assert_eq!(sync_last_name_tag("Привет", false, 6), None);
        assert_eq!(sync_last_name_tag("🔥", false, 1), None);
    }
}
