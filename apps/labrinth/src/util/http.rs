use std::{future::Future, sync::LazyLock};

use anyhow::{Result, anyhow};
use reqwest::Response;

fn client_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .default_headers(reqwest::header::HeaderMap::from_iter([(
            reqwest::header::USER_AGENT,
            reqwest::header::HeaderValue::from_static(concat!(
                "Modrinth/Labrinth/",
                env!("COMPILATION_DATE"),
                " (support@modrinth.com)"
            )),
        )]))
        .timeout(std::time::Duration::from_secs(30))
}

pub static HTTP_CLIENT: LazyLock<reqwest::Client> =
    LazyLock::new(|| client_builder().build().unwrap());

/// Same as [`HTTP_CLIENT`] but never follows redirects, for requests whose
/// body and authorization must only ever reach the configured endpoint.
pub static AI_HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    client_builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap()
});

pub trait ResponseExt: Sized {
    /// Turns an error status into an error which includes the response body.
    fn error_for_status_ext(self) -> impl Future<Output = Result<Self>> + Send;
}

impl ResponseExt for Response {
    async fn error_for_status_ext(self) -> Result<Self> {
        let status = self.status();
        if !status.is_client_error() && !status.is_server_error() {
            return Ok(self);
        }

        let status_error = self.error_for_status_ref().err();
        let body = self
            .text()
            .await
            .unwrap_or_else(|_| "(non-UTF-8 response body)".to_owned());
        let message = format!("http status {status}: {body}");
        match status_error {
            Some(error) => Err(anyhow::Error::new(error).context(message)),
            None => Err(anyhow!(message)),
        }
    }
}
