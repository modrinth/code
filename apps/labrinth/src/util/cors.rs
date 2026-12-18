use actix_cors::Cors;

// Updating this? Remember to update the ratelimit CORS too!
pub fn default_cors() -> Cors {
    Cors::default()
        .allow_any_origin()
        .allow_any_header()
        .allow_any_method()
        // actix-cors' "any method" set omits QUERY, which is used by the
        // project flag run results endpoint.
        .allowed_methods(["QUERY"])
        .max_age(3600)
        .send_wildcard()
}
