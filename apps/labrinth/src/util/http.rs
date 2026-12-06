use std::sync::LazyLock;

pub static HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .default_headers(reqwest::header::HeaderMap::from_iter([(
            reqwest::header::USER_AGENT,
            reqwest::header::HeaderValue::from_static(concat!(
                "Labrinth/",
                env!("COMPILATION_DATE")
            )),
        )]))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .unwrap()
});
