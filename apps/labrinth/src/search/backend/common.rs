use crate::routes::ApiError;
use crate::search::SearchRequest;
use crate::util::error::Context;
use anyhow::anyhow;
use std::borrow::Cow;

const MAX_SEARCH_QUERY_CHARS: usize = 256;

pub struct ParsedSearchRequest<'a> {
    pub offset: usize,
    pub hits_per_page: usize,
    pub page: usize,
    pub index: &'a str,
    pub query: &'a str,
}

pub fn parse_search_request(
    info: &SearchRequest,
) -> Result<ParsedSearchRequest<'_>, ApiError> {
    let offset = info
        .offset
        .as_deref()
        .unwrap_or("0")
        .parse::<usize>()
        .request_context("invalid offset")?;
    let limit = info
        .limit
        .as_deref()
        .unwrap_or("10")
        .parse::<usize>()
        .request_context("invalid limit")?
        .min(100);
    let hits_per_page = if limit == 0 { 1 } else { limit };

    let query = info.query.as_deref().unwrap_or_default();
    if query.chars().count() > MAX_SEARCH_QUERY_CHARS {
        return Err(ApiError::Request(anyhow!(
            "search query must be at most {MAX_SEARCH_QUERY_CHARS} characters"
        )));
    }

    Ok(ParsedSearchRequest {
        offset,
        hits_per_page,
        page: offset / hits_per_page + 1,
        index: info.index.as_deref().unwrap_or("relevance"),
        query,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchIndex {
    Relevance,
    Downloads,
    Follows,
    Updated,
    Newest,
    MinecraftJavaServerVerifiedPlays2w,
    MinecraftJavaServerPlayersOnline,
}

pub struct SearchSort {
    pub index: SearchIndex,
}

pub fn parse_search_index(
    index: &str,
    new_filters: Option<&str>,
) -> Result<SearchSort, ApiError> {
    // TODO: this is a dumb hack, the frontend should pass the project type it's filtering directly
    let is_server = new_filters
        .is_some_and(|f| f.contains("project_types = minecraft_java_server"));

    Ok(match index {
        "relevance" => SearchSort {
            index: if is_server {
                SearchIndex::MinecraftJavaServerVerifiedPlays2w
            } else {
                SearchIndex::Relevance
            },
        },
        "downloads" => SearchSort {
            index: SearchIndex::Downloads,
        },
        "follows" => SearchSort {
            index: SearchIndex::Follows,
        },
        "updated" | "date_modified" => SearchSort {
            index: SearchIndex::Updated,
        },
        "newest" | "date_created" => SearchSort {
            index: SearchIndex::Newest,
        },
        "minecraft_java_server.verified_plays_2w" => SearchSort {
            index: SearchIndex::MinecraftJavaServerVerifiedPlays2w,
        },
        "minecraft_java_server.ping.data.players_online" => SearchSort {
            index: SearchIndex::MinecraftJavaServerPlayersOnline,
        },
        i => return Err(ApiError::Request(anyhow!("invalid index '{i}'"))),
    })
}

/// How negated predicates on version-scoped fields (loaders, game versions,
/// ...) are evaluated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExclusionScope {
    /// A project matches when at least one version satisfies the combined
    /// predicates, including the negations. This is the historical default:
    /// `categories NOT IN ['folia']` means "has a version without folia".
    #[default]
    Version,
    /// A project is excluded when any searchable version matches a negated
    /// predicate: `categories NOT IN ['folia']` means "has no version with
    /// folia", independently of the positive predicates.
    Project,
}

pub fn parse_exclusion_scope(
    info: &SearchRequest,
) -> Result<ExclusionScope, ApiError> {
    Ok(match info.exclusion_scope.as_deref() {
        None | Some("version") => ExclusionScope::Version,
        Some("project") => ExclusionScope::Project,
        Some(scope) => {
            return Err(ApiError::Request(anyhow!(
                "invalid exclusion_scope '{scope}'"
            )));
        }
    })
}

pub fn combined_search_filters(info: &SearchRequest) -> Option<Cow<'_, str>> {
    if let Some(filters) = info.new_filters.as_deref() {
        return Some(filters.into());
    }

    match (info.filters.as_deref(), info.version.as_deref()) {
        (Some(f), Some(v)) => Some(format!("({f}) AND ({v})").into()),
        (Some(f), None) => Some(f.into()),
        (None, Some(v)) => Some(v.into()),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{ExclusionScope, parse_exclusion_scope};
    use crate::search::SearchRequest;

    fn request(exclusion_scope: Option<&str>) -> SearchRequest {
        let mut request: SearchRequest = serde_json::from_str("{}").unwrap();
        request.exclusion_scope = exclusion_scope.map(ToOwned::to_owned);
        request
    }

    #[test]
    fn exclusion_scope_defaults_to_version() {
        assert_eq!(
            parse_exclusion_scope(&request(None)).unwrap(),
            ExclusionScope::Version
        );
        assert_eq!(
            parse_exclusion_scope(&request(Some("version"))).unwrap(),
            ExclusionScope::Version
        );
    }

    #[test]
    fn exclusion_scope_accepts_project() {
        assert_eq!(
            parse_exclusion_scope(&request(Some("project"))).unwrap(),
            ExclusionScope::Project
        );
    }

    #[test]
    fn exclusion_scope_rejects_unknown_values() {
        assert!(parse_exclusion_scope(&request(Some("global"))).is_err());
    }
}
