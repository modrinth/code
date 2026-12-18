use crate::auth::UserWithScopes;
use crate::database::models::delphi_report_item::DelphiVerdict;
use crate::models::ids::{
    ImageId, ProjectId, ReportId, ThreadId, ThreadMessageId,
};
use crate::models::pats::Scopes;
use crate::models::projects::{ApprovalProvenance, LegacyProjectStatus};
use crate::models::thread_issues::ThreadIssue;
use crate::models::users::User;
use ariadne::ids::UserId;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Thread {
    pub id: ThreadId,
    #[serde(rename = "type")]
    pub type_: ThreadType,
    pub project_id: Option<ProjectId>,
    pub report_id: Option<ReportId>,
    pub messages: Vec<ThreadMessage>,
    pub issues: Vec<ThreadIssue>,
    pub members: Vec<User>,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ThreadMessage {
    pub id: ThreadMessageId,
    pub author_id: Option<UserId>,
    pub body: MessageBody,
    pub created: DateTime<Utc>,
    pub hide_identity: bool,
}

#[derive(
    Debug, Clone, Serialize, Deserialize, utoipa::ToSchema, strum::AsRefStr,
)]
#[serde(tag = "type", rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum MessageBody {
    Text {
        body: String,
        #[serde(default)]
        private: bool,
        replying_to: Option<ThreadMessageId>,
        #[serde(default)]
        associated_images: Vec<ImageId>,
    },
    StatusChange {
        new_status: LegacyProjectStatus,
        old_status: LegacyProjectStatus,
    },
    ReviewWithdrawn {
        new_status: LegacyProjectStatus,
        old_status: LegacyProjectStatus,
    },
    AutoApproval {
        new_status: LegacyProjectStatus,
        old_status: LegacyProjectStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provenance: Option<ApprovalProvenance>,
    },
    TechReview {
        verdict: DelphiVerdict,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        safe_issues: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unsafe_issues: Option<u64>,
    },
    TechReviewEntered,
    TechReviewExited,
    TechReviewExitFileDeleted,
    ThreadClosure,
    ThreadReopen,
    Deleted {
        #[serde(default)]
        private: bool,
    },
}

impl MessageBody {
    pub fn is_private(&self) -> bool {
        match self {
            Self::Text { private, .. } | Self::Deleted { private } => *private,
            Self::TechReview { .. }
            | Self::TechReviewEntered
            | Self::TechReviewExited
            | Self::TechReviewExitFileDeleted => true,
            Self::StatusChange { .. }
            | Self::ReviewWithdrawn { .. }
            | Self::AutoApproval { .. }
            | Self::ThreadClosure
            | Self::ThreadReopen => false,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ThreadType {
    Report,
    Project,
    DirectMessage,
}

impl std::fmt::Display for ThreadType {
    fn fmt(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(fmt, "{}", self.as_str())
    }
}

impl ThreadType {
    // These are constant, so this can remove unnecessary allocations (`to_string`)
    pub fn as_str(&self) -> &'static str {
        match self {
            ThreadType::Report => "report",
            ThreadType::Project => "project",
            ThreadType::DirectMessage => "direct_message",
        }
    }

    pub fn from_string(string: &str) -> ThreadType {
        match string {
            "report" => ThreadType::Report,
            "project" => ThreadType::Project,
            "direct_message" => ThreadType::DirectMessage,
            _ => ThreadType::DirectMessage,
        }
    }
}

impl Thread {
    pub fn from(
        data: crate::database::models::DBThread,
        users: Vec<User>,
        user: &UserWithScopes,
    ) -> Self {
        let thread_type = data.type_;

        Thread {
            id: data.id.into(),
            type_: thread_type,
            project_id: data.project_id.map(|x| x.into()),
            report_id: data.report_id.map(|x| x.into()),
            messages: data
                .messages
                .into_iter()
                .filter(|x| {
                    user.scopes.contains(Scopes::MODERATION_READ)
                        || !x.body.is_private()
                })
                .map(|x| ThreadMessage::from(x, user))
                .collect(),
            issues: data
                .issues
                .into_iter()
                .map(|issue| ThreadIssue::from(issue, user))
                .collect(),
            members: users,
        }
    }
}

impl ThreadMessage {
    pub fn from(
        data: crate::database::models::DBThreadMessage,
        user: &UserWithScopes,
    ) -> Self {
        Self {
            id: data.id.into(),
            author_id: if data.hide_identity
                && !user.scopes.contains(Scopes::MODERATION_READ)
            {
                None
            } else {
                data.author_id.map(|x| x.into())
            },
            body: data.body,
            created: data.created,
            hide_identity: data.hide_identity,
        }
    }
}
