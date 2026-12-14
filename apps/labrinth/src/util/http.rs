use std::sync::LazyLock;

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
