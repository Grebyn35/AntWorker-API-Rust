//! The user record's domain types (ADR-0025).

use platform::{
    errors::Internal,
    types::{EmailAddress, Invalid, Timestamp, UserId, Version, one_line},
};
use serde::Serialize;
use utoipa::{
    PartialSchema, ToSchema,
    openapi::{ObjectBuilder, RefOr, Schema, Type},
};

/// An account's email address, and whether the account proved it (AUTH-025).
#[derive(Clone, Debug)]
pub(crate) struct Address {
    /// The address.
    pub(crate) email: EmailAddress,
    /// Whether the account proved that it holds the address (AUTH-031).
    pub(crate) verified: bool,
}

/// The most characters a display name has (ACCOUNTS-003).
const NAME_MAX_CHARS: usize = 100;

/// How a user appears to others: text of at most 100 characters as given, trimmed, with each run
/// of whitespace inside collapsed to one space, in Unicode Normalization Form C, of 1 to 100
/// characters, with no control character (ACCOUNTS-003). It is personal data, so `Debug` doesn't show it (OBS-04).
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(crate) struct DisplayName(String);

impl std::fmt::Debug for DisplayName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DisplayName([redacted])")
    }
}

impl DisplayName {
    /// The name in `value`, normalized, or why it isn't one.
    pub(crate) fn parse(value: &str) -> Result<Self, Invalid> {
        one_line(
            value,
            NAME_MAX_CHARS,
            "Enter a name.",
            "A name has at most 100 characters.",
        )
        .map(Self)
    }

    /// A name the database holds, which was normalized when it was stored.
    pub(super) fn from_stored(name: String) -> Self {
        Self(name)
    }

    /// The normalized name.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialSchema for DisplayName {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::String)
            .min_length(Some(1))
            .max_length(Some(NAME_MAX_CHARS))
            .into()
    }
}

impl ToSchema for DisplayName {}

/// The caller's own user record (ACCOUNTS-001).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct Profile {
    /// The user's ID.
    pub(crate) id: UserId,
    /// The user's email address.
    pub(crate) email: EmailAddress,
    /// The user's name.
    pub(crate) name: DisplayName,
    /// Whether the user proved they receive email at the address.
    pub(crate) email_verified: bool,
    // part: files
    /// The path of the public download of the user's avatar, absent while they have none
    /// (ACCOUNTS-011, ADR-0281).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub(crate) avatar_url: Option<String>,
    // end part: files
}

/// The caller's own record, with its version, which its `ETag` names (ACCOUNTS-001, API-13).
#[derive(Clone, Debug)]
pub(crate) struct Current {
    /// The record.
    pub(crate) profile: Profile,
    /// Its version.
    pub(crate) version: Version,
}

/// What renaming oneself sets (ACCOUNTS-007).
#[derive(Clone, Debug)]
pub(crate) struct Rename {
    /// The new name.
    pub(crate) name: DisplayName,
}

/// How a user appears where another reads them, such as to the other members of a workspace they
/// share (ACCOUNTS-005).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublicProfile {
    /// The user's ID.
    pub(crate) id: UserId,
    /// The user's email address.
    pub(crate) email: EmailAddress,
    /// The user's name.
    pub(crate) name: DisplayName,
    // part: files
    /// The path of the public download of the user's avatar, if they have one (ACCOUNTS-011).
    pub(crate) avatar_url: Option<String>,
    // end part: files
}

/// Where an export stands (ACCOUNTS-022).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ExportState {
    /// Its archive is being built.
    Pending,
    /// Its archive is built, and downloads until it expires.
    Ready,
    /// The last attempt of its job failed, or it was still pending 24 hours after its request
    /// (ACCOUNTS-027), so it has no archive.
    Failed,
}

impl ExportState {
    /// The state named `name`, as the database's `export_state` names it.
    pub(super) fn from_name(name: &str) -> Result<Self, Internal> {
        match name {
            "pending" => Ok(Self::Pending),
            "ready" => Ok(Self::Ready),
            "failed" => Ok(Self::Failed),
            _ => Err(Internal::new(
                "an export's state that accounts doesn't know",
            )),
        }
    }
}

/// An export of the caller's data (ACCOUNTS-022).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct Export {
    /// The export's ID.
    pub(crate) id: uuid::Uuid,
    /// Where it stands.
    pub(crate) state: ExportState,
    /// When it was requested.
    pub(crate) created_at: Timestamp,
    /// When its archive was built, or null until it is.
    pub(crate) ready_at: Option<Timestamp>,
    /// When it expires: 7 days after it became ready, or after its request while it isn't
    /// (ADR-0127).
    pub(crate) expires_at: Timestamp,
    /// The size of its archive, in bytes, or null until it is built.
    pub(crate) size_bytes: Option<u64>,
}

/// The user's record, as their export holds it (the accounts spec's "What an export holds").
#[derive(Clone, Debug, Serialize)]
pub(super) struct ExportedProfile {
    pub(super) id: UserId,
    pub(super) email: EmailAddress,
    pub(super) name: DisplayName,
    pub(super) email_verified: bool,
    pub(super) created_at: Timestamp,
    pub(super) updated_at: Timestamp,
}

/// The most characters a version of the terms of service has (ACCOUNTS-035).
const TERMS_VERSION_MAX_CHARS: usize = 64;

/// A version of the deployment's terms of service, which names one text of them: 1 to 64
/// characters, each an ASCII letter, a digit, `.`, `-` or `_`, such as `v3` (ACCOUNTS-035).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(crate) struct TermsVersion(String);

impl TermsVersion {
    /// The version in `value`, or why it isn't one: `invalid_version`.
    pub(crate) fn parse(value: &str) -> Result<Self, Invalid> {
        let characters =
            |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_');
        if (1..=TERMS_VERSION_MAX_CHARS).contains(&value.len()) && value.bytes().all(characters) {
            Ok(Self(value.to_owned()))
        } else {
            Err(Invalid::new(
                "invalid_version",
                "A version has 1 to 64 characters, each an ASCII letter, a digit, '.', '-' or '_'.",
            ))
        }
    }

    /// A version the database holds, which was parsed when it was stored.
    pub(super) fn from_stored(version: String) -> Self {
        Self(version)
    }

    /// The version.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialSchema for TermsVersion {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::String)
            .min_length(Some(1))
            .max_length(Some(TERMS_VERSION_MAX_CHARS))
            .pattern(Some("^[A-Za-z0-9._-]+$"))
            .into()
    }
}

impl ToSchema for TermsVersion {}

/// The deployment's terms of service: the version in force, and where a user reads them, an
/// `https` URL with a host and no user or password, as the URL Standard serializes it
/// (ACCOUNTS-035).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Terms {
    version: TermsVersion,
    url: String,
}

impl Terms {
    /// The terms of `version`, which a user reads at `url`, or `None` when `url` isn't such a
    /// URL.
    pub(crate) fn new(version: TermsVersion, url: &str) -> Option<Self> {
        let url = url::Url::parse(url).ok()?;
        let readable = url.scheme() == "https"
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none();
        readable.then(|| Self {
            version,
            url: url.into(),
        })
    }

    /// The version in force.
    pub(crate) fn version(&self) -> &TermsVersion {
        &self.version
    }

    /// Where a user reads them, as the URL Standard serializes it.
    pub(crate) fn url(&self) -> &str {
        &self.url
    }
}

/// The deployment's terms of service, and the caller's acceptance of the version in force
/// (ACCOUNTS-036).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct UserTerms {
    /// The version in force, which an acceptance names.
    pub(crate) version: TermsVersion,
    /// Where a user reads them.
    pub(crate) url: String,
    /// When the caller accepted the version in force, or null while they haven't.
    pub(crate) accepted_at: Option<Timestamp>,
}

/// A version of the terms that the user accepted, as their export holds it (ACCOUNTS-038).
#[derive(Clone, Debug, Serialize)]
pub(super) struct ExportedAcceptance {
    pub(super) terms_version: TermsVersion,
    pub(super) created_at: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_003_a_display_name_is_trimmed_collapsed_and_normalized() {
        let name = DisplayName::parse("  Ada \t\n  Lovelace  ").unwrap();
        assert_eq!(name.as_str(), "Ada Lovelace");
        // "e" followed by a combining acute accent becomes one character in form C.
        let composed = DisplayName::parse("Rene\u{301}e").unwrap();
        assert_eq!(composed.as_str(), "Ren\u{e9}e");
    }

    #[test]
    fn accounts_003_a_display_name_holds_no_control_character() {
        for control in ["A\u{0}da", "A\u{1b}da", "A\u{7f}da", "A\u{9b}da"] {
            assert_eq!(
                DisplayName::parse(control).unwrap_err().code,
                "control_character"
            );
        }
        // A tab and a next line (U+0085) are whitespace, which is collapsed.
        let collapsed = DisplayName::parse("Ada\t\u{85}Lovelace").unwrap();
        assert_eq!(collapsed.as_str(), "Ada Lovelace");
    }

    #[test]
    fn accounts_003_a_display_name_has_1_to_100_characters() {
        assert_eq!(DisplayName::parse(" \t ").unwrap_err().code, "required");
        assert_eq!(DisplayName::parse("é").unwrap().as_str(), "é");
        assert!(DisplayName::parse(&"é".repeat(100)).is_ok());
        assert_eq!(
            DisplayName::parse(&"a".repeat(101)).unwrap_err().code,
            "too_long"
        );
    }

    #[test]
    fn accounts_003_a_display_name_holds_at_most_100_characters_as_given() {
        // Of the bound's length, then once more with white space after it, which was taken once
        // trimmed.
        let longest = "a".repeat(100);
        assert!(DisplayName::parse(&longest).is_ok());
        assert_eq!(
            DisplayName::parse(&format!("{longest} ")).unwrap_err().code,
            "too_long"
        );
        // Within the bound, with white space around it and inside it, which normalizing removes.
        let padded = format!(" {}  {} ", "a".repeat(48), "b".repeat(48));
        assert_eq!(padded.chars().count(), 100);
        assert_eq!(
            DisplayName::parse(&padded).unwrap().as_str(),
            format!("{} {}", "a".repeat(48), "b".repeat(48))
        );
    }

    #[test]
    fn accounts_035_a_version_of_the_terms_has_1_to_64_letters_digits_dots_hyphens_or_underscores()
    {
        for version in ["a", "2027-01-15", "v3", "A.b_c-9", &"a".repeat(64)] {
            assert_eq!(TermsVersion::parse(version).unwrap().as_str(), version);
        }
        for version in [
            "",
            &"a".repeat(65),
            "2027 01",
            "2027/01",
            " v3",
            "v3\n",
            "versión",
        ] {
            assert_eq!(
                TermsVersion::parse(version).unwrap_err().code,
                "invalid_version",
                "{version:?}"
            );
        }
    }

    #[test]
    fn accounts_035_the_terms_are_read_at_an_https_url_with_a_host_and_no_user_or_password() {
        let version = || TermsVersion::parse("2027-01-15").unwrap();
        // As the URL Standard serializes it: the host lowercased, the empty path a slash.
        let terms = Terms::new(version(), "https://Example.COM").unwrap();
        assert_eq!(terms.url(), "https://example.com/");
        let terms = Terms::new(version(), "https://example.com/legal/terms?lang=en#use").unwrap();
        assert_eq!(terms.url(), "https://example.com/legal/terms?lang=en#use");
        for url in [
            "http://example.com/terms",
            "https://ada@example.com/terms",
            "https://:secret@example.com/terms",
            "javascript:alert(1)",
            "file:///etc/terms",
            "/terms",
            "",
        ] {
            assert!(Terms::new(version(), url).is_none(), "{url:?}");
        }
    }
}
