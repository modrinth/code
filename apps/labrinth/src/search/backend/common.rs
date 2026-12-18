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
