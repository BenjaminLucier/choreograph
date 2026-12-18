//! Mentions: `@m_7c2k3d` in a message's `short` or `full` names a member, who then gets the
//! message "for you" (spec section 5).

use std::collections::BTreeSet;

/// How many characters follow `m_` in a public id.
const SUFFIX: usize = 6;

/// The public ids mentioned in `text`, sorted and without repeats. A mention is `@`, `m_` and six
/// lowercase letters or digits, with no letter or digit before the `@` (so an address such as
/// `a@m_abcdef.com` has none) and none after the id (so `@m_abcdefg` names nobody). Whether the
/// id belongs to a member is for the caller to find out.
pub(crate) fn parse(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (at, _) in text.match_indices('@') {
        if text[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
        {
            continue;
        }
        let rest = &text[at + 1..];
        let Some(suffix) = rest.strip_prefix("m_") else {
            continue;
        };
        let mut chars = suffix.chars();
        let id: String = chars.by_ref().take(SUFFIX).collect();
        let is_id = id.len() == SUFFIX && id.bytes().all(is_id_byte);
        if is_id && !chars.next().is_some_and(char::is_alphanumeric) {
            found.insert(format!("m_{id}"));
        }
    }
    found
}

fn is_id_byte(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::parse;

    fn ids(text: &str) -> Vec<String> {
        parse(text).into_iter().collect()
    }

    #[test]
    fn a_mention_is_at_m_underscore_and_six_lowercase_characters() {
        assert_eq!(ids("ping @m_7c2k3d now"), ["m_7c2k3d"]);
        assert_eq!(ids("@m_7c2k3d"), ["m_7c2k3d"]);
        assert_eq!(ids("(@m_7c2k3d), and @m_abcdef."), ["m_7c2k3d", "m_abcdef"]);
        assert_eq!(ids("@m_7c2k3d @m_7c2k3d"), ["m_7c2k3d"]);
    }

    #[test]
    fn anything_else_is_not_a_mention() {
        for text in [
            "@m_7c2k",
            "@m_7c2k3dx",
            "@m_7C2K3D",
            "m_7c2k3d",
            "a@m_7c2k3d",
            "@ m_7c2k3d",
            "@msg_0123456789",
            "@m_é2k3dx",
            "",
        ] {
            assert!(parse(text).is_empty(), "{text:?}");
        }
    }

    #[test]
    fn text_with_other_characters_around_it_still_finds_the_ids() {
        assert_eq!(
            ids("héllo ✅ @m_7c2k3d 日本語 @m_abcdef"),
            ["m_7c2k3d", "m_abcdef"]
        );
        assert_eq!(ids("@@m_7c2k3d"), ["m_7c2k3d"]);
    }
}
