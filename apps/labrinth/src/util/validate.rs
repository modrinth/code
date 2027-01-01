use std::{fmt::Write, sync::LazyLock};

use itertools::Itertools;
use regex::Regex;
use validator::{ValidationErrors, ValidationErrorsKind};

use crate::models::pats::Scopes;

pub static RE_URL_SAFE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^[a-zA-Z0-9-]+$"#).unwrap());

// only used for versions
// TODO: percent-encode version names in URLs instead of treating them as slugs
pub static RE_URL_SAFE_RELAXED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^[a-zA-Z0-9!@$()`.+,_"-]+$"#).unwrap());

//TODO: In order to ensure readability, only the first error is printed, this may need to be expanded on in the future!
pub fn validation_errors_to_string(
    errors: ValidationErrors,
    adder: Option<String>,
) -> String {
    let mut output = String::new();

    let map = errors.into_errors();

    let key_option = map.keys().next();

    if let Some(field) = key_option
        && let Some(error) = map.get(field)
    {
        return match error {
            ValidationErrorsKind::Struct(errors) => {
                validation_errors_to_string(
                    *errors.clone(),
                    Some(format!("of item {field}")),
                )
            }
            ValidationErrorsKind::List(list) => {
                if let Some((index, errors)) = list.iter().next() {
                    output.push_str(&validation_errors_to_string(
                        *errors.clone(),
                        Some(format!("of list {field} with index {index}")),
                    ));
                }

                output
            }
            ValidationErrorsKind::Field(errors) => {
                if let Some(error) = errors.first() {
                    if let Some(adder) = adder {
                        write!(
                                &mut output,
                                "Field {field} {adder} failed validation with error: {}",
                                error.code
                            ).unwrap();
                    } else {
                        write!(
                            &mut output,
                            "Field {field} failed validation with error: {}",
                            error.code
                        )
                        .unwrap();
                    }
                }

                output
            }
        };
    }

    String::new()
}

pub fn validate_deps(
    values: &[crate::models::projects::Dependency],
) -> Result<(), validator::ValidationError> {
    if values
        .iter()
        .duplicates_by(|x| {
            format!(
                "{}-{}-{}",
                x.version_id.unwrap_or(crate::models::ids::VersionId(0)),
                x.project_id.unwrap_or(crate::models::ids::ProjectId(0)),
                x.file_name.as_deref().unwrap_or_default()
            )
        })
        .next()
        .is_some()
    {
        return Err(validator::ValidationError::new("duplicate dependency"));
    }

    Ok(())
}

pub fn validate_url(value: &str) -> Result<(), validator::ValidationError> {
    let url = url::Url::parse(value)
        .ok()
        .ok_or_else(|| validator::ValidationError::new("invalid URL"))?;

    if url.scheme() != "https" {
        return Err(validator::ValidationError::new("URL must be https"));
    }

    Ok(())
}

fn validate_link_url(value: &str) -> Result<(), validator::ValidationError> {
    const MAX_LINK_URL_CHARS: usize = 2048;
    if value.chars().count() > MAX_LINK_URL_CHARS {
        return Err(validator::ValidationError::new(
            "URL must be at most 2048 characters",
        ));
    }

    validate_url(value)
}

pub fn validate_url_hashmap_optional_values(
    values: &std::collections::HashMap<String, Option<String>>,
) -> Result<(), validator::ValidationError> {
    for value in values.values().flatten() {
        validate_link_url(value)?;
    }

    Ok(())
}

pub fn validate_url_hashmap_values(
    values: &std::collections::HashMap<String, String>,
) -> Result<(), validator::ValidationError> {
    for value in values.values() {
        validate_link_url(value)?;
    }

    Ok(())
}

pub fn validate_no_restricted_scopes(
    value: &Scopes,
) -> Result<(), validator::ValidationError> {
    if value.is_restricted() || value.intersects(Scopes::staff()) {
        return Err(validator::ValidationError::new(
            "Restricted scopes not allowed",
        ));
    }

    Ok(())
}

pub fn validate_name(value: &str) -> Result<(), validator::ValidationError> {
    if value.trim().is_empty() {
        return Err(validator::ValidationError::new(
            "Name cannot contain only whitespace.",
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_name_with_valid_input() {
        let result = validate_name("My Test mod");
        assert!(result.is_ok());
    }

    #[test]
    fn validate_name_with_invalid_input_returns_error() {
        let result = validate_name("  ");
        assert!(result.is_err());
    }

    fn assert_url_safe_regex(
        regex: &LazyLock<Regex>,
        value: &str,
        expected_valid: bool,
    ) {
        assert_eq!(
            regex.is_match(value),
            expected_valid,
            "unexpected URL-safe validation result for `{value}`"
        );
    }

    fn assert_url_safe_slug(slug: &str, expected_valid: bool) {
        assert_url_safe_regex(&RE_URL_SAFE, slug, expected_valid);
    }

    fn assert_url_safe_version(version: &str, expected_valid: bool) {
        assert_url_safe_regex(&RE_URL_SAFE_RELAXED, version, expected_valid);
    }

    #[test]
    fn url_safe_regex_accepts_allowed_slug_punctuation() {
        for slug in ["valid-slug", "Valid-Slug", "valid123"] {
            assert_url_safe_slug(slug, true);
        }
    }

    #[test]
    fn url_safe_regex_rejects_unsafe_slug_punctuation() {
        for slug in [
            "invalid_slug",
            "invalid.slug",
            "invalid/slug",
            "../invalid",
            r#"invalid"slug"#,
            "invalid$slug",
            "invalid slug",
            "invalid#slug",
        ] {
            assert_url_safe_slug(slug, false);
        }
    }

    #[test]
    fn url_safe_relaxed_regex_accepts_legacy_version_punctuation() {
        for version in [
            "1.0.0",
            "1.0.0+build",
            "version$beta",
            r#"version"quoted"#,
            "version!@$()`.+,_-",
        ] {
            assert_url_safe_version(version, true);
        }
    }

    #[test]
    fn url_safe_relaxed_regex_rejects_non_version_safe_punctuation() {
        for version in [
            "invalid/version",
            "../invalid",
            "invalid space",
            "invalid#version",
        ] {
            assert_url_safe_version(version, false);
        }
    }
}
