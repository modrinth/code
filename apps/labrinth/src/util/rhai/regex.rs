use std::sync::Arc;

use dashmap::DashMap;
use regex::Regex;
use rhai::{Array, Dynamic, EvalAltResult, Module};

const MAX_CACHED_PATTERNS: usize = 1024;
const MAX_PATTERN_BYTES: usize = 4096;

/// Cache of compiled regular expressions shared by every function in a
/// [`module`].
///
/// Compiling a [`Regex`] is significantly more expensive than running a match,
/// and scripts tend to reuse the same handful of patterns across a call, so
/// compiled patterns are kept around for the lifetime of the Rhai engine that
/// owns this cache.
#[derive(Default)]
pub struct RegexCache {
    compiled: DashMap<String, Regex>,
}

impl RegexCache {
    pub fn new() -> Self {
        Self::default()
    }

    fn get_or_compile(
        &self,
        pattern: &str,
    ) -> Result<Regex, Box<EvalAltResult>> {
        if let Some(compiled) = self.compiled.get(pattern) {
            return Ok(compiled.clone());
        }

        if pattern.len() > MAX_PATTERN_BYTES {
            return Err(format!(
                "regex pattern exceeds {MAX_PATTERN_BYTES} bytes"
            )
            .into());
        }

        let compiled = Regex::new(pattern)
            .map_err(|error| format!("invalid regex pattern: {error}"))?;

        self.store(pattern, &compiled);

        Ok(compiled)
    }

    fn store(&self, pattern: &str, compiled: &Regex) {
        if self.compiled.len() >= MAX_CACHED_PATTERNS {
            let evicted =
                self.compiled.iter().next().map(|entry| entry.key().clone());
            if let Some(key) = evicted {
                self.compiled.remove(&key);
            }
        }

        // `Regex` clones share the compiled program, so this is cheap.
        self.compiled.insert(pattern.to_owned(), compiled.clone());
    }
}

/// Builds a Rhai module exposing regular-expression helpers in the `regex`
/// namespace, backed by a fresh [`RegexCache`].
pub fn module() -> Module {
    module_with_cache(Arc::new(RegexCache::new()))
}

/// Like [`module`], but shares an existing [`RegexCache`] across engines or
/// call sites.
pub fn module_with_cache(cache: Arc<RegexCache>) -> Module {
    let mut module = Module::new();

    let match_cache = cache.clone();
    module.set_native_fn(
        "is_match",
        move |pattern: &str, text: &str| -> Result<bool, Box<EvalAltResult>> {
            Ok(match_cache.get_or_compile(pattern)?.is_match(text))
        },
    );

    let find_cache = cache.clone();
    module.set_native_fn(
        "find",
        move |pattern: &str,
              text: &str|
              -> Result<Dynamic, Box<EvalAltResult>> {
            let compiled = find_cache.get_or_compile(pattern)?;
            Ok(match compiled.find(text) {
                Some(found) => Dynamic::from(found.as_str().to_owned()),
                None => Dynamic::UNIT,
            })
        },
    );

    let find_all_cache = cache.clone();
    module.set_native_fn(
        "find_all",
        move |pattern: &str, text: &str| -> Result<Array, Box<EvalAltResult>> {
            let compiled = find_all_cache.get_or_compile(pattern)?;
            Ok(compiled
                .find_iter(text)
                .map(|found| Dynamic::from(found.as_str().to_owned()))
                .collect())
        },
    );

    let replace_cache = cache;
    module.set_native_fn(
        "replace_all",
        move |pattern: &str,
              text: &str,
              replacement: &str|
              -> Result<String, Box<EvalAltResult>> {
            let compiled = replace_cache.get_or_compile(pattern)?;
            Ok(compiled.replace_all(text, replacement).into_owned())
        },
    );

    module
}

#[cfg(test)]
mod tests {
    use rhai::Engine;

    use super::RegexCache;

    fn engine() -> Engine {
        let mut engine = Engine::new();
        engine.register_static_module(
            "regex",
            std::sync::Arc::new(super::module()).into(),
        );
        engine
    }

    #[test]
    fn matches_and_extracts() {
        let engine = engine();

        assert!(
            engine
                .eval::<bool>(r#"regex::is_match("^ab+c$", "abbbc")"#)
                .unwrap()
        );
        assert!(
            !engine
                .eval::<bool>(r#"regex::is_match("^ab+c$", "abd")"#) // typos:ignore
                .unwrap()
        );

        assert_eq!(
            engine
                .eval::<String>(r#"regex::find("\\d+", "abc123def")"#)
                .unwrap(),
            "123"
        );
        assert!(
            engine
                .eval::<rhai::Dynamic>(r#"regex::find("\\d+", "abc")"#)
                .unwrap()
                .is_unit()
        );

        assert_eq!(
            engine
                .eval::<rhai::Array>(r#"regex::find_all("\\d+", "a1b22c333")"#)
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            engine
                .eval::<String>(r##"regex::replace_all("\\d+", "a1b22", "#")"##)
                .unwrap(),
            "a#b#"
        );
    }

    #[test]
    fn invalid_patterns_are_errors() {
        let engine = engine();

        assert!(
            engine
                .eval::<bool>(r#"regex::is_match("(", "abc")"#)
                .is_err()
        );
    }

    #[test]
    fn reuses_compiled_patterns() {
        let cache = std::sync::Arc::new(RegexCache::new());
        let mut engine = Engine::new();
        engine.register_static_module(
            "regex",
            std::sync::Arc::new(super::module_with_cache(cache.clone())).into(),
        );

        engine
            .eval::<bool>(r#"regex::is_match("^abc$", "abc")"#)
            .unwrap();
        assert_eq!(cache.compiled.len(), 1);

        engine
            .eval::<bool>(r#"regex::is_match("^abc$", "abc")"#)
            .unwrap();
        assert_eq!(cache.compiled.len(), 1);
    }
}
