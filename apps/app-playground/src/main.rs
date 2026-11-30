#![recursion_limit = "256"]
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::time::{Duration, Instant};
use theseus::install::InstallJobStatus;
use theseus::pack::install_from::CreatePackLocation;
use theseus::prelude::*;

const MODPACKS: &[(&str, &str, &str)] = &[
    ("1KVo5zza", "OuZrT7BT", "Fabulously Optimized"),
    ("5FFgwNNP", "YQpPe5Iu", "Cobblemon Official Modpack"),
    ("Jkb29YJU", "3H4vNHWe", "COBBLEVERSE"),
    ("shFhR8Vx", "M5BnAIQy", "Better MC Fabric"),
    ("4BV47HRn", "bdRIjRgs", "Better MC Forge"),
    ("EGs3lC8D", "wBoOXWbr", "Prominence II"),
];

async fn install_modpacks() -> theseus::Result<()> {
    let mut job_ids = Vec::new();
    for (project_id, version_id, title) in MODPACKS {
        let job = theseus::install::create_modpack_instance(
            CreatePackLocation::FromVersionId {
                project_id: (*project_id).to_owned(),
                version_id: (*version_id).to_owned(),
                title: (*title).to_owned(),
                icon_url: None,
            },
            None,
        )
        .await?;
        println!("queued {title} as job {}", job.job_id);
        job_ids.push(job.job_id);
    }

    let started = Instant::now();
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let jobs = theseus::install::list_jobs(true)
            .await?
            .into_iter()
            .filter(|job| job_ids.contains(&job.job_id))
            .collect::<Vec<_>>();
        let pending = jobs
            .iter()
            .filter(|job| {
                matches!(
                    job.status,
                    InstallJobStatus::Queued | InstallJobStatus::Running
                )
            })
            .count();
        println!(
            "[{:>4}s] {pending} of {} install jobs still running",
            started.elapsed().as_secs(),
            job_ids.len()
        );
        if pending == 0 {
            for job in jobs {
                println!("  {:?} {:?}", job.status, job.error);
            }
            return Ok(());
        }
    }
}

async fn time_content_query(instance_id: &str) -> theseus::Result<(f64, usize)> {
    let started = Instant::now();
    let (items, modpack) = tokio::join!(
        theseus::instance::get_content_items(instance_id, None),
        theseus::instance::get_linked_modpack_info(instance_id, None),
    );
    if let Err(error) = modpack {
        println!("  get_linked_modpack_info failed: {error}");
    }
    Ok((started.elapsed().as_secs_f64() * 1000.0, items?.len()))
}

async fn run_pass(label: &str, instances: &[(String, String)]) -> theseus::Result<()> {
    println!("\n== {label}");
    for (id, name) in instances {
        let (ms, count) = time_content_query(id).await?;
        println!("{ms:>9.1} ms  {count:>4} items  {name}");
    }
    Ok(())
}

#[tokio::main]
async fn main() -> theseus::Result<()> {
    theseus::install_crypto_provider();
    let _log_guard = theseus::start_logger("ModrinthApp");

    State::init("ModrinthApp".to_owned()).await?;

    if theseus::instance::list().await?.is_empty() {
        install_modpacks().await?;
    }

    let instances = theseus::instance::list()
        .await?
        .into_iter()
        .map(|metadata| (metadata.instance.id, metadata.instance.name))
        .collect::<Vec<_>>();

    run_pass("first pass", &instances).await?;
    run_pass("repeat", &instances).await?;

    if let [(busy_id, busy_name), rest @ ..] = instances.as_slice()
        && !rest.is_empty()
    {
        println!("\n== contended (sync + update check running on {busy_name})");
        let busy = busy_id.clone();
        let background = tokio::spawn(async move {
            let started = Instant::now();
            let sync = theseus::instance::sync_content_files(&busy).await;
            let sync_ms = started.elapsed().as_secs_f64() * 1000.0;
            let updates = theseus::instance::refresh_content_updates(&busy).await;
            let total_ms = started.elapsed().as_secs_f64() * 1000.0;
            println!(
                "background: sync {sync_ms:.1} ms ({}), update check done at {total_ms:.1} ms ({})",
                if sync.is_ok() { "ok" } else { "err" },
                if updates.is_ok() { "ok" } else { "err" },
            );
        });
        for (id, name) in rest {
            let (ms, count) = time_content_query(id).await?;
            println!("{ms:>9.1} ms  {count:>4} items  {name}");
        }
        let _ = background.await;
    }

    println!("\n== modpack content card (counts vs full list)");
    for (id, name) in &instances {
        let started = Instant::now();
        let counts =
            theseus::instance::get_linked_modpack_content_counts(id).await?;
        let counts_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let items =
            theseus::instance::get_linked_modpack_content(id, None).await?;
        let list_ms = started.elapsed().as_secs_f64() * 1000.0;
        let mut list_counts = std::collections::HashMap::new();
        for item in &items {
            *list_counts.entry(item.project_type).or_insert(0u32) += 1;
        }
        let mut counts = counts.into_iter().collect::<Vec<_>>();
        counts.sort_by_key(|(project_type, _)| format!("{project_type:?}"));
        let mut list_counts = list_counts.into_iter().collect::<Vec<_>>();
        list_counts.sort_by_key(|(project_type, _)| format!("{project_type:?}"));
        println!(
            "{name}: counts {counts_ms:.1} ms {counts:?} | full list {list_ms:.1} ms {list_counts:?}"
        );
    }

    println!("\n== modpack updates (before and after background update check)");
    for (id, name) in instances.iter().rev() {
        let before = theseus::instance::get_linked_modpack_info(id, None).await;
        let started = Instant::now();
        let refreshed = theseus::instance::refresh_content_updates(id).await;
        let refresh_ms = started.elapsed().as_secs_f64() * 1000.0;
        let after = theseus::instance::get_linked_modpack_info(id, None).await;
        let describe = |info: &theseus::Result<Option<theseus::data::LinkedModpackInfo>>| match info {
            Ok(Some(info)) => format!(
                "{} {:?}",
                info.version.as_ref().map_or("?", |v| v.version_number.as_str()),
                info.update_version_id
            ),
            Ok(None) => "not linked".to_owned(),
            Err(error) => format!("error: {error}"),
        };
        println!(
            "{name}: before={} | refresh {refresh_ms:.0} ms ({}) | after={}",
            describe(&before),
            refreshed.err().map_or("ok".to_owned(), |error| error.to_string()),
            describe(&after)
        );
    }

    Ok(())
}
