use std::collections::HashMap;

use crate::database::models::project_item::{LinkUrl, ProjectQueryResult};
use crate::database::models::version_item::VersionQueryResult;
use crate::models::exp;
use crate::models::ids::{
    CollectionId, FileId, GalleryImageId, OrganizationId, ProjectId, TeamId,
    ThreadId, ThreadIssueId, VersionId,
};
use crate::models::minecraft::legacy_game_version_name;
use crate::routes::{FileHash, HashAlgorithm};
use ariadne::ids::UserId;
use chrono::{DateTime, Utc};
use itertools::Itertools;

use serde::{Deserialize, Serialize};
use url::Url;
use validator::Validate;

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub enum ApprovalReason {
    ByUser(UserId),
    Auto(ApprovalProvenance),
}

/// Why a project's review outcome changed.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReviewOutcomeReason {
    ByUser { reason: Option<String> },
    Auto { provenance: ApprovalProvenance },
}

/// A project history entry, including its actor and timestamp.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProjectHistoryEntry {
    pub id: i64,
    pub project_id: ProjectId,
    pub done_by: Option<UserId>,
    pub occurred_at: DateTime<Utc>,
    pub delta: ProjectDelta,
}

/// A durable record of a project's lifecycle or state change.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProjectDelta {
    Created,
    Deleted,
    AutoApprovalCancelled,
    AutoApprovalScheduled {
        provenance: ApprovalProvenance,
        scheduled_for: DateTime<Utc>,
    },
    ChangeVisibility {
        from: ProjectVisibility,
        to: ProjectVisibility,
    },
    ChangeInReview {
        from: bool,
        to: bool,
    },
    ChangeReviewOutcome {
        from: ReviewOutcome,
        to: ReviewOutcome,
        reason: Option<ReviewOutcomeReason>,
    },
}

/// Evidence captured when automatic approval is scheduled or performed.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ApprovalProvenance {
    pub trigger: AutoApprovalCause,

    pub resolved_issue_ids: Vec<ThreadIssueId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AutoApprovalCause {
    Resubmission { user_id: UserId },
    TechnicalReviewNoDetails,
    ProjectFlags { ruleset_id: uuid::Uuid },
    ScanCompleted { report_id: i64, scan_id: String },
    RulesChanged { revision: i64, user_id: UserId },
    ModeratorTechnicalReviewPass { user_id: UserId },
    LocalVerdictsUpdated { user_id: UserId },
    GlobalVerdictsUpdated { user_id: UserId },
}

/// A project returned from the API
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Project {
    /// The ID of the project, encoded as a base62 string.
    pub id: ProjectId,
    /// The slug of a project, used for vanity URLs
    pub slug: Option<String>,
    /// The aggregated project typos of the versions of this project
    pub project_types: Vec<String>,
    /// The aggregated games of the versions of this project
    pub games: Vec<String>,
    /// The team of people that has ownership of this project.
    pub team_id: TeamId,
    /// The optional organization of people that have ownership of this project.
    pub organization: Option<OrganizationId>,
    /// The title or name of the project.
    pub name: String,
    /// A short description of the project.
    pub summary: String,
    /// A long form description of the project.
    pub description: String,

    /// The date at which the project was first published.
    pub published: DateTime<Utc>,

    /// The date at which the project was first published.
    pub updated: DateTime<Utc>,

    /// The date at which the project was first approved.
    //pub approved: Option<DateTime<Utc>>,
    pub approved: Option<DateTime<Utc>>,
    /// The date at which the project entered the moderation queue
    pub queued: Option<DateTime<Utc>>,

    /// The visibility requested by the project owner.
    pub visibility: ProjectVisibility,
    pub status: crate::models::v2::projects::ProjectStatus,
    pub requested_status: Option<crate::models::v2::projects::ProjectStatus>,
    /// Whether the project is currently queued for review.
    pub in_review: bool,
    /// The latest moderation outcome, which caps public visibility.
    pub review_outcome: ReviewOutcome,

    /// DEPRECATED: moved to threads system
    /// The rejection data of the project
    pub moderator_message: Option<ModeratorMessage>,

    /// The license of this project
    pub license: License,

    /// The total number of downloads the project has had.
    pub downloads: u32,
    /// The total number of followers this project has accumulated
    pub followers: u32,

    /// A list of the categories that the project is in.
    pub categories: Vec<String>,

    /// A list of the categories that the project is in.
    pub additional_categories: Vec<String>,
    /// A list of loaders this project supports
    pub loaders: Vec<String>,

    /// A list of ids for versions of the project.
    pub versions: Vec<VersionId>,
    /// The URL of the icon of the project
    pub icon_url: Option<String>,
    /// The URL of the unoptimized icon of the project
    pub raw_icon_url: Option<String>,

    /// A collection of links to the project's various pages.
    pub link_urls: HashMap<String, Link>,

    /// A string of URLs to visual content featuring the project
    pub gallery: Vec<GalleryItem>,

    /// The color of the project (picked from icon)
    pub color: Option<u32>,

    /// Listed collections with the `featured` flag that include this project.
    #[serde(default)]
    pub featured_in: Vec<CollectionId>,

    /// The thread of the moderation messages of the project
    pub thread_id: ThreadId,

    /// The monetization status of this project
    pub monetization_status: MonetizationStatus,

    /// The status of the manual review of the migration of side types of this project
    pub side_types_migration_review_status: SideTypesMigrationReviewStatus,

    #[serde(flatten)]
    pub components: exp::ProjectQuery,
    /// Aggregated loader-fields across its myriad of versions
    #[serde(flatten)]
    pub fields: HashMap<String, Vec<serde_json::Value>>,
}

/// Projects typed Minecraft metadata into the flattened compatibility fields.
fn minecraft_version_fields(
    component: &exp::minecraft::ModVersion,
    mrpack: bool,
) -> HashMap<String, serde_json::Value> {
    let mut fields = HashMap::from([(
        "game_versions".to_owned(),
        serde_json::Value::Array(
            component
                .game_versions
                .iter()
                .map(|name| {
                    serde_json::Value::String(
                        legacy_game_version_name(&name.0).to_owned(),
                    )
                })
                .collect(),
        ),
    )]);
    if let Some(environment) = component.environment {
        fields.insert("environment".to_owned(), environment.as_str().into());
    }
    if mrpack {
        fields.insert(
            "mrpack_loaders".to_owned(),
            serde_json::Value::Array(
                component
                    .mrpack_loaders
                    .iter()
                    .map(|loader| loader.as_str().into())
                    .collect(),
            ),
        );
    }
    fields
}

fn minecraft_games(java: bool, bedrock: bool) -> Vec<String> {
    let mut games = Vec::new();
    if java {
        games.push("minecraft-java".to_owned());
    }
    if bedrock {
        games.push("minecraft-bedrock".to_owned());
    }
    games
}

impl Project {
    /// Raw conversion from the database model. Callers must go through
    /// [`Project::from_db_for_viewer`] or [`Project::from_db_unredacted`] so
    /// that review-state visibility is an explicit decision.
    fn from_db(data: ProjectQueryResult) -> Self {
        let mut fields: HashMap<String, Vec<serde_json::Value>> =
            HashMap::new();
        let mrpack = data.inner.loaders.iter().any(|loader| loader == "mrpack");
        if let Some(metadata) = &data.minecraft_mod_metadata {
            fields.insert(
                "game_versions".to_owned(),
                metadata
                    .game_versions
                    .iter()
                    .map(|name| legacy_game_version_name(&name.0))
                    .unique()
                    .map(|name| serde_json::Value::String(name.to_owned()))
                    .collect(),
            );
            if !metadata.environments.is_empty() {
                fields.insert(
                    "environment".to_owned(),
                    metadata
                        .environments
                        .iter()
                        .map(|value| value.as_str().into())
                        .collect(),
                );
            }
            if mrpack {
                fields.insert(
                    "mrpack_loaders".to_owned(),
                    metadata
                        .mrpack_loaders
                        .iter()
                        .map(|value| value.as_str().into())
                        .collect(),
                );
            }
        }
        let m = data.inner;
        let games = minecraft_games(
            !m.loaders.is_empty()
                || m.components.minecraft_java_server.is_some(),
            m.components.minecraft_bedrock_server.is_some(),
        );
        Self {
            id: m.id.into(),
            slug: m.slug,
            project_types: data.project_types,
            games,
            team_id: m.team_id.into(),
            organization: m.organization_id.map(|i| i.into()),
            name: m.name,
            summary: m.summary,
            description: m.description,
            published: m.published,
            updated: m.updated,
            approved: m.approved,
            queued: m.queued,
            status: crate::models::v2::projects::ProjectStatus::from_state(
                m.visibility,
                m.in_review,
                m.review_outcome,
            ),
            requested_status: Some(
                crate::models::v2::projects::ProjectStatus::from_visibility(
                    m.visibility,
                ),
            ),
            visibility: m.visibility,
            in_review: m.in_review,
            review_outcome: m.review_outcome,
            moderator_message: if let Some(message) = m.moderation_message {
                Some(ModeratorMessage {
                    message,
                    body: m.moderation_message_body,
                })
            } else {
                None
            },
            license: License {
                id: m.license.clone(),
                name: match spdx::Expression::parse(&m.license) {
                    Ok(spdx_expr) => {
                        let mut vec: Vec<&str> = Vec::new();
                        for node in spdx_expr.iter() {
                            if let spdx::expression::ExprNode::Req(req) = node
                                && let Some(id) = req.req.license.id()
                            {
                                vec.push(id.full_name);
                            }
                        }
                        // spdx crate returns AND/OR operations in postfix order
                        // and it would be a lot more effort to make it actually in order
                        // so let's just ignore that and make them comma-separated
                        vec.join(", ")
                    }
                    Err(_) => "".to_string(),
                },
                url: m.license_url,
            },
            downloads: m.downloads as u32,
            followers: m.follows as u32,
            categories: data.categories,
            additional_categories: data.additional_categories,
            loaders: m.loaders,
            versions: data.versions.into_iter().map(|v| v.into()).collect(),
            icon_url: m.icon_url,
            raw_icon_url: m.raw_icon_url,
            link_urls: data
                .urls
                .into_iter()
                .map(|d| (d.platform.to_string(), Link::from(d)))
                .collect(),
            gallery: data
                .gallery_items
                .into_iter()
                .map(|x| GalleryItem {
                    id: x.id.map(|id| GalleryImageId(id as u32)),
                    url: x.image_url,
                    raw_url: x.raw_image_url,
                    featured: x.featured,
                    name: x.name,
                    description: x.description,
                    created: x.created,
                    ordering: x.ordering,
                })
                .collect(),
            color: m.color,
            featured_in: data
                .featured_in
                .into_iter()
                .map(|id| id.into())
                .collect(),
            thread_id: data.thread_id.into(),
            monetization_status: m.monetization_status,
            side_types_migration_review_status: m
                .side_types_migration_review_status,
            fields,
            components: data.components,
        }
    }
}

impl Project {
    /// Builds a project response for a specific viewer. Review state
    /// (`in_review`) is hidden from viewers who are neither moderators nor
    /// members of the project's team or organization.
    pub fn from_db_for_viewer(
        data: ProjectQueryResult,
        can_view_review: bool,
    ) -> Self {
        let mut project = Project::from_db(data);
        if !can_view_review {
            project.in_review = false;
        }
        project
    }

    /// Builds a complete project with unredacted review state for internal
    /// server-side use (rule evaluation, validation, moderation internals).
    /// Never serialize the result to a viewer who is not a moderator or a
    /// member of the project's team or organization.
    pub fn from_db_unredacted(data: ProjectQueryResult) -> Self {
        Project::from_db(data)
    }

    pub fn effective_visibility(&self) -> ProjectVisibility {
        crate::database::models::DBProject::calculate_effective_visibility(
            self.visibility,
            self.review_outcome,
        )
    }

    pub fn is_hidden(&self) -> bool {
        self.effective_visibility() == ProjectVisibility::Private
    }

    pub fn is_searchable(&self) -> bool {
        self.effective_visibility() == ProjectVisibility::Public
    }

    pub fn is_approved(&self) -> bool {
        self.review_outcome == ReviewOutcome::Approved
    }

    // Matches the from QueryProject, but with a ResultSearchProject
    // pub fn from_search(m: ResultSearchProject) -> Option<Self> {
    //     let project_id = ProjectId(parse_base62(&m.project_id).ok()?);
    //     let team_id = TeamId(parse_base62(&m.team_id).ok()?);
    //     let organization_id = m
    //         .organization_id
    //         .and_then(|id| Some(OrganizationId(parse_base62(&id).ok()?)));
    //     let thread_id = ThreadId(parse_base62(&m.thread_id).ok()?);
    //     let versions = m
    //         .versions
    //         .iter()
    //         .filter_map(|id| Some(VersionId(parse_base62(id).ok()?)))
    //         .collect();
    //
    //     let approved = DateTime::parse_from_rfc3339(&m.date_created).ok()?;
    //     let published = DateTime::parse_from_rfc3339(&m.date_published).ok()?.into();
    //     let approved = if approved == published {
    //         None
    //     } else {
    //         Some(approved.into())
    //     };
    //
    //     let updated = DateTime::parse_from_rfc3339(&m.date_modified).ok()?.into();
    //     let queued = m
    //         .date_queued
    //         .and_then(|dq| DateTime::parse_from_rfc3339(&dq).ok())
    //         .map(|d| d.into());
    //
    //     let visibility = ProjectVisibility::from_string(&m.visibility);
    //     let in_review = m.in_review;
    //     let review_outcome = ReviewOutcome::from_string(&m.review_outcome);
    //
    //     let license_url = m.license_url;
    //     let icon_url = m.icon_url;
    //
    //     // Loaders
    //     let mut loaders = m.loaders;
    //     let mrpack_loaders_strings =
    //         m.project_loader_fields
    //             .get("mrpack_loaders")
    //             .cloned()
    //             .map(|v| {
    //                 v.into_iter()
    //                     .filter_map(|v| v.as_str().map(String::from))
    //                     .collect_vec()
    //             });
    //
    //     // If the project has a mrpack loader,  keep only 'loaders' that are not in the mrpack_loaders
    //     if let Some(ref mrpack_loaders) = mrpack_loaders_strings {
    //         loaders.retain(|l| !mrpack_loaders.contains(l));
    //     }
    //
    //     // Categories
    //     let mut categories = m.display_categories.clone();
    //     categories.retain(|c| !loaders.contains(c));
    //     if let Some(ref mrpack_loaders) = mrpack_loaders_strings {
    //         categories.retain(|l| !mrpack_loaders.contains(l));
    //     }
    //
    //     // Additional categories
    //     let mut additional_categories = m.categories.clone();
    //     additional_categories.retain(|c| !categories.contains(c));
    //     additional_categories.retain(|c| !loaders.contains(c));
    //     if let Some(ref mrpack_loaders) = mrpack_loaders_strings {
    //         additional_categories.retain(|l| !mrpack_loaders.contains(l));
    //     }
    //
    //     let games = m.games;
    //
    //     let monetization_status = m
    //         .monetization_status
    //         .as_deref()
    //         .map(MonetizationStatus::from_string)
    //         .unwrap_or(MonetizationStatus::Monetized);
    //
    //     let link_urls = m
    //         .links
    //         .into_iter()
    //         .map(|d| (d.platform.to_string(), Link::from(d)))
    //         .collect();
    //
    //     let gallery = m
    //         .gallery_items
    //         .into_iter()
    //         .map(|x| GalleryItem {
    //             url: x.image_url,
    //             featured: x.featured,
    //             name: x.name,
    //             description: x.description,
    //             created: x.created,
    //             ordering: x.ordering,
    //         })
    //         .collect();
    //
    //     Some(Self {
    //         id: project_id,
    //         slug: m.slug,
    //         project_types: m.project_types,
    //         games,
    //         team_id,
    //         organization: organization_id,
    //         name: m.name,
    //         summary: m.summary,
    //         description: "".to_string(), // Body is potentially huge, do not store in search
    //         published,
    //         updated,
    //         approved,
    //         queued,
    //         visibility,
    //         in_review,
    //         review_outcome,
    //         moderator_message: None, // Deprecated
    //         license: License {
    //             id: m.license.clone(),
    //             name: match spdx::Expression::parse(&m.license) {
    //                 Ok(spdx_expr) => {
    //                     let mut vec: Vec<&str> = Vec::new();
    //                     for node in spdx_expr.iter() {
    //                         if let spdx::expression::ExprNode::Req(req) = node {
    //                             if let Some(id) = req.req.license.id() {
    //                                 vec.push(id.full_name);
    //                             }
    //                         }
    //                     }
    //                     // spdx crate returns AND/OR operations in postfix order
    //                     // and it would be a lot more effort to make it actually in order
    //                     // so let's just ignore that and make them comma-separated
    //                     vec.join(", ")
    //                 }
    //                 Err(_) => "".to_string(),
    //             },
    //             url: license_url,
    //         },
    //         downloads: m.downloads as u32,
    //         followers: m.follows as u32,
    //         categories,
    //         additional_categories,
    //         loaders,
    //         versions,
    //         icon_url,
    //         link_urls,
    //         gallery,
    //         color: m.color,
    //         thread_id,
    //         monetization_status,
    //         fields: m
    //             .project_loader_fields
    //             .into_iter()
    //             .map(|(k, v)| (k, v.into_iter().collect()))
    //             .collect(),
    //     })
    // }
}
#[derive(Serialize, Deserialize, Clone, Debug, utoipa::ToSchema)]
pub struct GalleryItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<GalleryImageId>,
    pub url: String,
    pub raw_url: String,
    pub featured: bool,
    pub name: Option<String>,
    pub description: Option<String>,
    pub created: DateTime<Utc>,
    pub ordering: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, utoipa::ToSchema)]
pub struct ModeratorMessage {
    pub message: String,
    pub body: Option<String>,
}

pub const DEFAULT_LICENSE_ID: &str = "LicenseRef-All-Rights-Reserved";

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct License {
    pub id: String,
    pub name: String,
    pub url: Option<String>,
}

#[derive(
    Debug,
    Clone,
    Serialize,
    Deserialize,
    Validate,
    Eq,
    PartialEq,
    utoipa::ToSchema,
)]
pub struct Link {
    pub platform: String,
    pub donation: bool,
    #[validate(
        custom(function = "crate::util::validate::validate_url"),
        length(max = 2048)
    )]
    pub url: String,
}
impl From<LinkUrl> for Link {
    fn from(data: LinkUrl) -> Self {
        Self {
            platform: data.platform.to_string(),
            donation: data.platform.is_donation(),
            url: data.url,
        }
    }
}

#[cfg(test)]
mod project_state_tests {
    use super::{
        ApprovalProvenance, AutoApprovalCause, LegacyProjectStatus,
        ProjectDelta, ProjectVisibility, ReviewOutcome, ReviewOutcomeReason,
    };

    #[test]
    fn in_review_history_uses_kind_discriminator() {
        let delta = serde_json::to_value(ProjectDelta::ChangeInReview {
            from: false,
            to: true,
        })
        .unwrap();
        assert_eq!(
            delta,
            serde_json::json!({
                "kind": "change_in_review",
                "from": false,
                "to": true,
            })
        );
    }

    #[test]
    fn project_history_deltas_round_trip() {
        let provenance = ApprovalProvenance {
            trigger: AutoApprovalCause::TechnicalReviewNoDetails,

            resolved_issue_ids: Vec::new(),
        };
        for delta in [
            ProjectDelta::Created,
            ProjectDelta::Deleted,
            ProjectDelta::AutoApprovalCancelled,
            ProjectDelta::AutoApprovalScheduled {
                provenance: provenance.clone(),
                scheduled_for: "2026-11-24T12:00:00Z".parse().unwrap(),
            },
            ProjectDelta::ChangeInReview {
                from: false,
                to: true,
            },
            ProjectDelta::ChangeInReview {
                from: true,
                to: false,
            },
            ProjectDelta::ChangeVisibility {
                from: ProjectVisibility::Public,
                to: ProjectVisibility::Private,
            },
            ProjectDelta::ChangeReviewOutcome {
                from: ReviewOutcome::NeverReviewed,
                to: ReviewOutcome::Approved,
                reason: Some(ReviewOutcomeReason::Auto {
                    provenance: provenance.clone(),
                }),
            },
            ProjectDelta::ChangeReviewOutcome {
                from: ReviewOutcome::Approved,
                to: ReviewOutcome::Withheld,
                reason: Some(ReviewOutcomeReason::ByUser {
                    reason: Some("Please fix the project description".into()),
                }),
            },
        ] {
            let value = serde_json::to_value(delta).unwrap();
            let decoded: ProjectDelta =
                serde_json::from_value(value.clone()).unwrap();
            assert_eq!(serde_json::to_value(decoded).unwrap(), value);
        }
        let delta = serde_json::to_value(ProjectDelta::ChangeReviewOutcome {
            from: ReviewOutcome::NeverReviewed,
            to: ReviewOutcome::Approved,
            reason: Some(ReviewOutcomeReason::Auto {
                provenance: provenance.clone(),
            }),
        })
        .unwrap();
        let message = serde_json::to_value(
            crate::models::threads::MessageBody::AutoApproval {
                old_status: LegacyProjectStatus::Processing,
                new_status: LegacyProjectStatus::Approved,
                provenance: Some(provenance),
            },
        )
        .unwrap();
        assert_eq!(delta["reason"]["type"], "auto");
        assert_eq!(
            delta["reason"]["provenance"]["trigger"]["kind"],
            "technical_review_no_details"
        );
        assert!(
            delta["reason"]["provenance"]
                .get("previous_status")
                .is_none()
        );
        assert_eq!(delta["reason"]["provenance"], message["provenance"]);
    }

    #[test]
    fn visibility_round_trips_and_ordering() {
        let values = [
            ProjectVisibility::Private,
            ProjectVisibility::Unlisted,
            ProjectVisibility::Public,
        ];
        assert!(values[0] < values[1] && values[1] < values[2]);
        for value in values {
            assert_eq!(ProjectVisibility::from_string(value.as_str()), value);
            let json = serde_json::to_string(&value).unwrap();
            assert_eq!(json, format!("\"{}\"", value.as_str()));
            assert_eq!(
                serde_json::from_str::<ProjectVisibility>(&json).unwrap(),
                value
            );
        }
        assert_eq!(
            ProjectVisibility::from_string("unknown"),
            ProjectVisibility::Private
        );
    }

    #[test]
    fn review_outcome_round_trips_and_effective_visibility_matrix() {
        use ProjectVisibility::{Private, Public, Unlisted};
        use ReviewOutcome::{Approved, NeverReviewed, Rejected, Withheld};
        for (outcome, expected) in [
            (NeverReviewed, [Private, Private, Private]),
            (Approved, [Private, Unlisted, Public]),
            (Rejected, [Private, Private, Private]),
            (Withheld, [Private, Unlisted, Unlisted]),
        ] {
            assert_eq!(ReviewOutcome::from_string(outcome.as_str()), outcome);
            let json = serde_json::to_string(&outcome).unwrap();
            assert_eq!(json, format!("\"{}\"", outcome.as_str()));
            assert_eq!(
                serde_json::from_str::<ReviewOutcome>(&json).unwrap(),
                outcome
            );
            for (visibility, effective) in
                [Private, Unlisted, Public].into_iter().zip(expected)
            {
                assert_eq!(
                    crate::database::models::DBProject::calculate_effective_visibility(
                        visibility,
                        outcome,
                    ),
                    effective,
                );
            }
        }
        assert_eq!(ReviewOutcome::from_string("unknown"), NeverReviewed);
    }

    #[test]
    fn removed_historical_states_are_unknown() {
        for value in ["scheduled", "archived"] {
            assert_eq!(
                LegacyProjectStatus::from_string(value),
                LegacyProjectStatus::Unknown
            );
            assert_eq!(
                serde_json::from_value::<LegacyProjectStatus>(
                    serde_json::json!(value)
                )
                .unwrap(),
                LegacyProjectStatus::Unknown
            );
        }
    }
}

/// Owner-selected visibility, ordered from least to most public.
#[derive(
    Serialize,
    Deserialize,
    Copy,
    Clone,
    Eq,
    PartialEq,
    Ord,
    PartialOrd,
    Hash,
    Debug,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ProjectVisibility {
    Private,
    Unlisted,
    Public,
}

impl ProjectVisibility {
    pub fn from_string(value: &str) -> Self {
        match value {
            "public" => Self::Public,
            "unlisted" => Self::Unlisted,
            _ => Self::Private,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Unlisted => "unlisted",
            Self::Public => "public",
        }
    }
}

impl std::fmt::Display for ProjectVisibility {
    fn fmt(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        fmt.write_str(self.as_str())
    }
}

/// The latest review outcome, independent of current queue membership.
#[derive(
    Serialize,
    Deserialize,
    Copy,
    Clone,
    Eq,
    PartialEq,
    Hash,
    Debug,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ReviewOutcome {
    NeverReviewed,
    Approved,
    Rejected,
    Withheld,
}

impl ReviewOutcome {
    pub fn from_string(value: &str) -> Self {
        match value {
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            "withheld" => Self::Withheld,
            _ => Self::NeverReviewed,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NeverReviewed => "never_reviewed",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Withheld => "withheld",
        }
    }

    pub fn max_visibility(&self) -> ProjectVisibility {
        match self {
            Self::Approved => ProjectVisibility::Public,
            Self::Withheld => ProjectVisibility::Unlisted,
            Self::NeverReviewed | Self::Rejected => ProjectVisibility::Private,
        }
    }
}

impl std::fmt::Display for ReviewOutcome {
    fn fmt(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        fmt.write_str(self.as_str())
    }
}

/// A review outcome that can be assigned to a project.
///
/// Unlike [`ReviewOutcome`], this excludes
/// [`ReviewOutcome::NeverReviewed`], since a project can never be
/// returned to a never-reviewed state once reviewed.
#[derive(
    Serialize, Deserialize, Copy, Clone, Eq, PartialEq, Debug, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SetReviewOutcome {
    Approved,
    Rejected,
    Withheld,
}

impl From<SetReviewOutcome> for ReviewOutcome {
    fn from(outcome: SetReviewOutcome) -> Self {
        match outcome {
            SetReviewOutcome::Approved => Self::Approved,
            SetReviewOutcome::Rejected => Self::Rejected,
            SetReviewOutcome::Withheld => Self::Withheld,
        }
    }
}

/// Historical event data only; never use this enum for current project state.
#[derive(
    Serialize,
    Deserialize,
    Copy,
    Clone,
    Eq,
    PartialEq,
    Hash,
    Debug,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LegacyProjectStatus {
    Approved,
    Rejected,
    Draft,
    Unlisted,
    Processing,
    Withheld,
    Private,
    #[serde(other)]
    Unknown,
}

impl LegacyProjectStatus {
    pub fn from_string(value: &str) -> Self {
        match value {
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            "draft" => Self::Draft,
            "unlisted" => Self::Unlisted,
            "processing" => Self::Processing,
            "withheld" => Self::Withheld,
            "private" => Self::Private,
            _ => Self::Unknown,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Draft => "draft",
            Self::Unlisted => "unlisted",
            Self::Processing => "processing",
            Self::Withheld => "withheld",
            Self::Private => "private",
            Self::Unknown => "unknown",
        }
    }

    pub fn as_friendly_str(&self) -> &'static str {
        match self {
            Self::Approved => "Listed",
            Self::Rejected => "Rejected",
            Self::Draft => "Draft",
            Self::Unlisted => "Unlisted",
            Self::Processing => "Under review",
            Self::Withheld => "Withheld",
            Self::Private => "Private",
            Self::Unknown => "Unknown",
        }
    }
}

impl std::fmt::Display for LegacyProjectStatus {
    fn fmt(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        fmt.write_str(self.as_str())
    }
}

#[derive(
    Serialize, Deserialize, Copy, Clone, Debug, Eq, PartialEq, utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum MonetizationStatus {
    ForceDemonetized,
    Demonetized,
    Monetized,
}

impl std::fmt::Display for MonetizationStatus {
    fn fmt(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        fmt.write_str(self.as_str())
    }
}

impl MonetizationStatus {
    pub fn from_string(string: &str) -> MonetizationStatus {
        match string {
            "force-demonetized" => MonetizationStatus::ForceDemonetized,
            "demonetized" => MonetizationStatus::Demonetized,
            "monetized" => MonetizationStatus::Monetized,
            _ => MonetizationStatus::Monetized,
        }
    }
    // These are constant, so this can remove unnecessary allocations (`to_string`)
    pub fn as_str(&self) -> &'static str {
        match self {
            MonetizationStatus::ForceDemonetized => "force-demonetized",
            MonetizationStatus::Demonetized => "demonetized",
            MonetizationStatus::Monetized => "monetized",
        }
    }
}

/// Represents the status of the manual review of the migration of side types of this
/// project to the new environment field.
#[derive(
    Serialize, Deserialize, Copy, Clone, Debug, Eq, PartialEq, utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum SideTypesMigrationReviewStatus {
    /// The project has been reviewed to use the new environment side types appropriately.
    Reviewed,
    /// The project has been automatically migrated to the new environment side types, but
    /// the appropriateness of such migration has not been reviewed.
    Pending,
}

impl SideTypesMigrationReviewStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            SideTypesMigrationReviewStatus::Reviewed => "reviewed",
            SideTypesMigrationReviewStatus::Pending => "pending",
        }
    }

    pub fn from_string(string: &str) -> SideTypesMigrationReviewStatus {
        match string {
            "reviewed" => SideTypesMigrationReviewStatus::Reviewed,
            "pending" => SideTypesMigrationReviewStatus::Pending,
            _ => SideTypesMigrationReviewStatus::Reviewed,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, utoipa::ToSchema)]
pub struct MissingAttributionFile {
    pub id: FileId,
    pub override_source: Option<OverrideSource>,
}

#[derive(Debug, Serialize, Deserialize, Clone, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OverrideSource {
    Flame {
        id: u32,
        title: String,
        url: String,
        icon_url: String,
    },
    Unknown,
}

#[derive(
    Debug, Serialize, Deserialize, Clone, PartialEq, Eq, utoipa::ToSchema,
)]
pub struct FlameProject {
    pub id: u32,
    pub title: String,
    pub url: String,
    pub icon_url: String,
}

#[derive(
    Debug, Serialize, Deserialize, Clone, PartialEq, Eq, utoipa::ToSchema,
)]
#[serde(untagged)]
pub enum AttributionLicense {
    Spdx(String),
    Custom { name: String },
}

#[derive(
    Debug, Serialize, Deserialize, Clone, PartialEq, Eq, utoipa::ToSchema,
)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AttributionResolutionKind {
    License {
        license: AttributionLicense,
        link_to_work: Url,
    },
    GloballyAllowed {
        link_to_work: Url,
    },
    MyProject {
        license: AttributionLicense,
    },
    SpecialPermissions {
        link_to_work: Url,
    },
    NoPermission {
        link_to_work: Option<Url>,
    },
}

#[derive(Debug, Serialize, Deserialize, Clone, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AttributionModerationStatusKind {
    NotAllowed,
    Approved,
    BadProof,
}

#[derive(Debug, Serialize, Deserialize, Clone, utoipa::ToSchema)]
pub struct AttributionModerationStatus {
    #[serde(flatten)]
    pub kind: AttributionModerationStatusKind,
    #[serde(default)]
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moderated_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moderated_by: Option<UserId>,
}

#[derive(Debug, Serialize, Deserialize, Clone, utoipa::ToSchema)]
pub struct AttributionResolution {
    #[serde(flatten)]
    pub kind: AttributionResolutionKind,
    #[serde(default)]
    pub moderation_status: Option<AttributionModerationStatus>,
    #[serde(default)]
    pub updated_by_moderator: bool,
    pub notes: String,
    pub image_urls: Vec<Url>,
}

/// A specific version of a project
#[derive(Debug, Serialize, Deserialize, Clone, utoipa::ToSchema)]
pub struct Version {
    /// The ID of the version, encoded as a base62 string.
    pub id: VersionId,
    /// The ID of the project this version is for.
    pub project_id: ProjectId,
    /// The ID of the author who published this version
    pub author_id: UserId,
    /// Whether the version is featured or not
    pub featured: bool,
    /// The name of this version
    pub name: String,
    /// The version number. Ideally will follow semantic versioning
    pub version_number: String,
    /// Project types for which this version is compatible with, extracted from Loader
    pub project_types: Vec<String>,
    /// Minecraft games supported by this version's components and loaders
    pub games: Vec<String>,
    /// The changelog for this version of the project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,

    /// The date that this version was published.
    pub date_published: DateTime<Utc>,
    /// The number of downloads this specific version has had.
    pub downloads: u32,
    /// The type of the release - `Alpha`, `Beta`, or `Release`.
    pub version_type: VersionType,
    /// The status of the version
    pub status: VersionStatus,
    /// The requested status of the version (used for scheduling)
    pub requested_status: Option<VersionStatus>,

    /// A list of files available for download for this version.
    pub files: Vec<VersionFile>,
    /// Files in this version that contain override files not yet attributed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files_missing_attribution: Vec<MissingAttributionFile>,
    /// A list of projects that this version depends on.
    pub dependencies: Vec<Dependency>,

    /// The loaders that this version works on
    pub loaders: Vec<Loader>,
    /// Ordering override, lower is returned first
    pub ordering: Option<i32>,

    #[serde(flatten)]
    pub components: exp::VersionQuery,
    // Legacy Minecraft compatibility fields are flattened during serialization.
    #[serde(deserialize_with = "skip_nulls")]
    #[serde(flatten)]
    pub fields: HashMap<String, serde_json::Value>,
}

pub fn skip_nulls<'de, D>(
    deserializer: D,
) -> Result<HashMap<String, serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let mut map = HashMap::deserialize(deserializer)?;
    map.retain(|_, v: &mut serde_json::Value| !v.is_null());
    Ok(map)
}

impl From<VersionQueryResult> for Version {
    fn from(data: VersionQueryResult) -> Version {
        let fields = data
            .inner
            .components
            .minecraft_mod
            .as_ref()
            .map(|component| {
                minecraft_version_fields(
                    component,
                    data.loaders.iter().any(|loader| loader == "mrpack"),
                )
            })
            .unwrap_or_default();
        let v = data.inner;
        let games = minecraft_games(
            !data.loaders.is_empty()
                || v.components.minecraft_java_server.is_some(),
            false,
        );
        Version {
            id: v.id.into(),
            project_id: v.project_id.into(),
            author_id: v.author_id.into(),
            featured: v.featured,
            name: v.name,
            version_number: v.version_number,
            project_types: data.project_types,
            games,
            changelog: Some(v.changelog),
            date_published: v.date_published,
            downloads: v.downloads as u32,
            version_type: match v.version_type.as_str() {
                "release" => VersionType::Release,
                "beta" => VersionType::Beta,
                "alpha" => VersionType::Alpha,
                _ => VersionType::Release,
            },
            ordering: v.ordering,

            status: v.status,
            requested_status: v.requested_status,
            files: data
                .files
                .into_iter()
                .map(|f| VersionFile {
                    id: Some(FileId(f.id.0 as u64)),
                    url: f.url,
                    filename: f.filename,
                    hashes: f.hashes,
                    primary: f.primary,
                    size: f.size,
                    file_type: f.file_type,
                })
                .collect(),
            dependencies: data
                .dependencies
                .into_iter()
                .map(|d| Dependency {
                    version_id: d.version_id.map(|i| VersionId(i.0 as u64)),
                    project_id: d.project_id.map(|i| ProjectId(i.0 as u64)),
                    file_name: d.file_name,
                    dependency_type: DependencyType::from_string(
                        d.dependency_type.as_str(),
                    ),
                    attribution: d.attribution,
                })
                .collect(),
            loaders: data.loaders.into_iter().map(Loader).collect(),
            fields,
            components: data.components,
            files_missing_attribution: Vec::new(),
        }
    }
}

/// A status decides the visibility of a project in search, URLs, and the whole site itself.
/// Listed - Version is displayed on project, and accessible by URL
/// Archived - Identical to listed but has a message displayed stating version is unsupported
/// Draft - Version is not displayed on project, and not accessible by URL
/// Unlisted - Version is not displayed on project, and accessible by URL
/// Scheduled - Version is scheduled to be released in the future
#[derive(
    Serialize, Deserialize, Copy, Clone, Eq, PartialEq, Debug, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum VersionStatus {
    Listed,
    Archived,
    Draft,
    Unlisted,
    Scheduled,
    Unknown,
}

impl std::fmt::Display for VersionStatus {
    fn fmt(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(fmt, "{}", self.as_str())
    }
}

impl VersionStatus {
    pub fn from_string(string: &str) -> VersionStatus {
        match string {
            "listed" => VersionStatus::Listed,
            "archived" => VersionStatus::Archived,
            "draft" => VersionStatus::Draft,
            "unlisted" => VersionStatus::Unlisted,
            "scheduled" => VersionStatus::Scheduled,
            _ => VersionStatus::Unknown,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            VersionStatus::Listed => "listed",
            VersionStatus::Archived => "archived",
            VersionStatus::Draft => "draft",
            VersionStatus::Unlisted => "unlisted",
            VersionStatus::Unknown => "unknown",
            VersionStatus::Scheduled => "scheduled",
        }
    }

    pub fn iterator() -> impl Iterator<Item = VersionStatus> {
        [
            VersionStatus::Listed,
            VersionStatus::Archived,
            VersionStatus::Draft,
            VersionStatus::Unlisted,
            VersionStatus::Scheduled,
            VersionStatus::Unknown,
        ]
        .iter()
        .copied()
    }

    // Version pages + info cannot be viewed
    pub fn is_hidden(&self) -> bool {
        match self {
            VersionStatus::Listed => false,
            VersionStatus::Archived => false,
            VersionStatus::Unlisted => false,

            VersionStatus::Draft => true,
            VersionStatus::Scheduled => true,
            VersionStatus::Unknown => true,
        }
    }

    // Whether version is listed on project / returned in aggregate routes
    pub fn is_listed(&self) -> bool {
        matches!(self, VersionStatus::Listed | VersionStatus::Archived)
    }

    // Whether a version status can be requested
    pub fn can_be_requested(&self) -> bool {
        match self {
            VersionStatus::Listed => true,
            VersionStatus::Archived => true,
            VersionStatus::Draft => true,
            VersionStatus::Unlisted => true,
            VersionStatus::Scheduled => false,

            VersionStatus::Unknown => false,
        }
    }
}

/// A single project file, with a url for the file and the file's hash
#[derive(Debug, Serialize, Deserialize, Clone, utoipa::ToSchema)]
pub struct VersionFile {
    /// The ID of the file. Every file has an ID once created, but it
    /// is not known until it indeed has been created.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<FileId>,
    /// A map of hashes of the file.  The key is the hashing algorithm
    /// and the value is the string version of the hash.
    #[schema(value_type = std::collections::HashMap<HashAlgorithm, FileHash>)]
    pub hashes: std::collections::HashMap<String, String>,
    /// A direct link to the file for downloading it.
    pub url: String,
    /// The filename of the file.
    pub filename: String,
    /// Whether the file is the primary file of a version
    pub primary: bool,
    /// The size in bytes of the file
    pub size: u32,
    /// The type of the file
    pub file_type: Option<FileType>,
}

/// A dendency which describes what versions are required, break support, or are optional to the
/// version's functionality
#[derive(
    Serialize, Deserialize, Clone, Debug, PartialEq, Eq, utoipa::ToSchema,
)]
pub struct Dependency {
    /// The specific version id that the dependency uses
    pub version_id: Option<VersionId>,
    /// The project ID that the dependency is synced with and auto-updated
    pub project_id: Option<ProjectId>,
    /// The filename of the dependency. Used exclusively for external mods on modpacks
    pub file_name: Option<String>,
    /// The type of the dependency
    pub dependency_type: DependencyType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribution: Option<DependencyAttribution>,
}

#[derive(
    Serialize, Deserialize, Clone, Debug, PartialEq, Eq, utoipa::ToSchema,
)]
pub struct DependencyAttribution {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flame_project: Option<FlameProject>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution: Option<AttributionResolutionKind>,
}

#[derive(
    Serialize, Deserialize, Copy, Clone, Eq, PartialEq, Debug, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum VersionType {
    Release,
    Beta,
    Alpha,
}

impl std::fmt::Display for VersionType {
    fn fmt(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        fmt.write_str(self.as_str())
    }
}

impl VersionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            VersionType::Release => "release",
            VersionType::Beta => "beta",
            VersionType::Alpha => "alpha",
        }
    }
}

#[derive(
    Serialize, Deserialize, Copy, Clone, Debug, PartialEq, Eq, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum DependencyType {
    Required,
    Optional,
    Incompatible,
    Embedded,
}

impl std::fmt::Display for DependencyType {
    fn fmt(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        fmt.write_str(self.as_str())
    }
}

impl DependencyType {
    // These are constant, so this can remove unnecessary allocations (`to_string`)
    pub fn as_str(&self) -> &'static str {
        match self {
            DependencyType::Required => "required",
            DependencyType::Optional => "optional",
            DependencyType::Incompatible => "incompatible",
            DependencyType::Embedded => "embedded",
        }
    }

    pub fn from_string(string: &str) -> DependencyType {
        match string {
            "required" => DependencyType::Required,
            "optional" => DependencyType::Optional,
            "incompatible" => DependencyType::Incompatible,
            "embedded" => DependencyType::Embedded,
            _ => DependencyType::Required,
        }
    }
}

#[derive(
    Serialize, Deserialize, Copy, Clone, Debug, PartialEq, Eq, utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum FileType {
    RequiredResourcePack,
    OptionalResourcePack,
    SourcesJar,
    DevJar,
    JavadocJar,
    Signature,
    Unknown,
}

impl std::fmt::Display for FileType {
    fn fmt(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        fmt.write_str(self.as_str())
    }
}

impl FileType {
    // These are constant, so this can remove unnecessary allocations (`to_string`)
    pub fn as_str(&self) -> &'static str {
        match self {
            FileType::RequiredResourcePack => "required-resource-pack",
            FileType::OptionalResourcePack => "optional-resource-pack",
            FileType::SourcesJar => "sources-jar",
            FileType::DevJar => "dev-jar",
            FileType::JavadocJar => "javadoc-jar",
            FileType::Unknown => "unknown",
            FileType::Signature => "signature",
        }
    }

    pub fn from_string(string: &str) -> FileType {
        match string {
            "required-resource-pack" => FileType::RequiredResourcePack,
            "optional-resource-pack" => FileType::OptionalResourcePack,
            "sources-jar" => FileType::SourcesJar,
            "dev-jar" => FileType::DevJar,
            "javadoc-jar" => FileType::JavadocJar,
            "unknown" => FileType::Unknown,
            "signature" => FileType::Signature,
            _ => FileType::Unknown,
        }
    }
}

/// A project loader
#[derive(
    Serialize, Deserialize, Clone, Debug, PartialEq, Eq, utoipa::ToSchema,
)]
#[serde(transparent)]
pub struct Loader(pub String);
