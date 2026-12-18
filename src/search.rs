//! Search: what a member asks for (spec section 6), checked, and the query text turned into
//! something FTS5 can't choke on. The query itself is `message::search`.

use jiff::Timestamp;

use crate::config::Limits;
use crate::message::{CheckError, check_tags};

/// How many messages a search returns when it doesn't say.
const DEFAULT_LIMIT: i64 = 20;

/// The most messages a search returns, whatever it asks for.
pub(crate) const MOST: i64 = 100;

/// The longest a query may be, in characters: a few dozen words, far more than a search needs.
pub(crate) const QUERY_CHARS: usize = 200;

/// A search that passed [`check`], ready to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Search {
    /// The query as an FTS5 `MATCH` expression; see [`match_expression`].
    pub(crate) expression: String,
    /// Only messages with every one of these tags; sorted, without repeats.
    pub(crate) tags: Vec<String>,
    /// Only messages by this member.
    pub(crate) from: Option<String>,
    /// Only messages sent at or after this instant.
    pub(crate) since: Option<Timestamp>,
    pub(crate) limit: i64,
}

/// What a member asked for, checked: a query with at least one word and at most [`QUERY_CHARS`]
/// characters, tags shaped as on a message (at most `tags_per_message`), `from` a public id,
/// `since` an RFC 3339 instant, and a `limit` of at least 1, kept to [`MOST`].
pub(crate) fn check(
    limits: &Limits,
    query: &str,
    tags: Option<Vec<String>>,
    from: Option<&str>,
    since: Option<&str>,
    limit: Option<i64>,
) -> Result<Search, CheckError> {
    let chars = query.chars().count();
    if chars > QUERY_CHARS {
        return Err(CheckError::TooLarge(format!(
            "query is {chars} characters; the most is {QUERY_CHARS}"
        )));
    }
    let expression = match_expression(query).ok_or_else(|| {
        CheckError::Invalid("query needs at least one word to look for".to_owned())
    })?;
    let tags = check_tags(
        limits,
        tags.unwrap_or_default(),
        limits.tags_per_message,
        "tags",
    )?;
    let from = from
        .map(|id| {
            if is_member_id(id) {
                Ok(id.to_owned())
            } else {
                Err(CheckError::Invalid(format!(
                    "from is {id:?}; it is a member's public id, such as m_7c2k3d"
                )))
            }
        })
        .transpose()?;
    let since = since
        .map(|text| {
            text.parse::<Timestamp>().map_err(|_| {
                CheckError::Invalid(format!(
                    "since is {text:?}; it is an RFC 3339 instant, such as 2026-12-17T10:00:00Z"
                ))
            })
        })
        .transpose()?;
    let limit = match limit {
        None => DEFAULT_LIMIT,
        Some(limit) if limit < 1 => {
            return Err(CheckError::Invalid(format!(
                "limit is {limit}; it is at least 1 (the default is {DEFAULT_LIMIT})"
            )));
        }
        Some(limit) => limit.min(MOST),
    };
    Ok(Search {
        expression,
        tags,
        from,
        since,
        limit,
    })
}

/// Whether `id` is shaped like a public id: `m_` and six more characters, as the schema checks.
fn is_member_id(id: &str) -> bool {
    id.len() == 8 && id.starts_with("m_")
}

/// The query as an FTS5 `MATCH` expression that can't be anything but words: each
/// whitespace-separated piece becomes a quoted string, with its own quotes doubled, and the
/// strings are joined by spaces, which FTS5 reads as "and". Inside a quoted string FTS5 treats
/// `*`, `-`, `:`, `^`, parentheses and the words `AND`, `OR`, `NOT` and `NEAR` as plain text, so
/// no query can be syntax that fails. A piece with no letter or digit in it (`-`, `""`, `*`) has
/// no word to look for and is dropped; `None` when nothing is left.
pub(crate) fn match_expression(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split_whitespace()
        .filter(|term| term.chars().any(char::is_alphanumeric))
        .map(|term| format!("\"{}\"", term.replace('"', "\"\"")))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

#[cfg(test)]
mod tests {
    use super::{MOST, QUERY_CHARS, check, match_expression};
    use crate::config::Limits;

    fn search(query: &str) -> Result<super::Search, &'static str> {
        check(&Limits::default(), query, None, None, None, None).map_err(|error| match error {
            super::CheckError::Invalid(_) => "invalid",
            super::CheckError::TooLarge(_) => "too_large",
        })
    }

    #[test]
    fn every_piece_of_a_query_becomes_a_quoted_string() {
        assert_eq!(
            match_expression("fixed invoice").unwrap(),
            r#""fixed" "invoice""#
        );
        assert_eq!(match_expression("  one\ttwo\n").unwrap(), r#""one" "two""#);
    }

    #[test]
    fn fts_syntax_is_quoted_into_plain_text() {
        let quoted = match_expression(r#"say "hi" NEAR/2 a* -b c:d (e OR f) ^g"#).unwrap();
        assert_eq!(
            quoted,
            r#""say" """hi""" "NEAR/2" "a*" "-b" "c:d" "(e" "OR" "f)" "^g""#
        );
    }

    #[test]
    fn a_piece_with_no_letter_or_digit_is_dropped_and_a_query_of_only_those_is_invalid() {
        assert_eq!(match_expression(r#"a - "" * b"#).unwrap(), r#""a" "b""#);
        for query in ["", "   ", "-", r#""""#, "* ( )"] {
            assert_eq!(search(query).unwrap_err(), "invalid", "{query:?}");
        }
    }

    #[test]
    fn a_query_of_200_characters_fits_and_201_is_too_large() {
        assert!(search(&"é".repeat(QUERY_CHARS)).is_ok());
        assert_eq!(
            search(&"é".repeat(QUERY_CHARS + 1)).unwrap_err(),
            "too_large"
        );
    }

    #[test]
    fn the_limit_defaults_to_20_is_kept_to_100_and_must_be_positive() {
        let limits = Limits::default();
        let limit = |limit| check(&limits, "x", None, None, None, limit).map(|s| s.limit);
        assert_eq!(limit(None).unwrap(), 20);
        assert_eq!(limit(Some(1)).unwrap(), 1);
        assert_eq!(limit(Some(MOST)).unwrap(), MOST);
        assert_eq!(limit(Some(MOST + 1)).unwrap(), MOST);
        assert_eq!(limit(Some(i64::MAX)).unwrap(), MOST);
        assert!(limit(Some(0)).is_err());
        assert!(limit(Some(-5)).is_err());
    }

    #[test]
    fn the_filters_are_checked_and_tags_are_sorted_without_repeats() {
        let limits = Limits::default();
        let tags = Some(vec!["b".to_owned(), "a".to_owned(), "b".to_owned()]);
        let found = check(
            &limits,
            "x",
            tags,
            Some("m_7c2k3d"),
            Some("2026-12-17T12:00:00+02:00"),
            None,
        )
        .unwrap();
        assert_eq!(found.tags, ["a", "b"]);
        assert_eq!(found.from.as_deref(), Some("m_7c2k3d"));
        assert_eq!(found.since.unwrap().to_string(), "2026-12-17T10:00:00Z");

        let bad_tag = Some(vec!["Not A Tag".to_owned()]);
        assert!(check(&limits, "x", bad_tag, None, None, None).is_err());
        assert!(check(&limits, "x", None, Some("7c2k3d"), None, None).is_err());
        assert!(check(&limits, "x", None, None, Some("yesterday"), None).is_err());
        // A date with no time or offset is not an instant.
        assert!(check(&limits, "x", None, None, Some("2026-12-17"), None).is_err());
    }
}
