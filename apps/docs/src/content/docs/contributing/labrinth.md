---
title: Modrinth API (labrinth)
description: Guide for contributing to Modrinth's backend
---

The [Modrinth API] is a Rust backend built with [Actix](https://actix.rs). It's part of our [monorepo](https://github.com/modrinth/code), in the `apps/labrinth` directory.

## Setup

### 1. Install prerequisites

- [Rust](https://www.rust-lang.org/tools/install)
- [Docker](https://docs.docker.com/get-started/get-docker/), including Docker Compose
- [CMake](https://cmake.org/download/)
- [`psql`](https://www.postgresql.org/docs/current/app-psql.html), the PostgreSQL command line client
- The sqlx CLI, using the same version as [the workspace](https://github.com/modrinth/code/blob/main/Cargo.toml):

```sh
cargo install sqlx-cli --version 0.9.0 --no-default-features --features rustls,postgres,sqlite
```

### 2. Set up .env

Clone [`https://github.com/modrinth/code`](https://github.com/modrinth/code), then run this in the workspace root folder:

```sh
cp apps/labrinth/.env.local apps/labrinth/.env
cp apps/meta-generator/.env.local apps/meta-generator/.env
```

The defaults work with the local services below.

### 3. Start the services

Run this in the workspace root folder and leave it running:

```sh
docker compose up
```

This starts the databases and other services the API depends on. The ones you're most likely to use directly are:

| Service                                 | Address                                               |
| --------------------------------------- | ----------------------------------------------------- |
| PostgreSQL                              | `localhost:5432`                                      |
| PostgreSQL (Minecraft metadata)         | `localhost:5433`                                      |
| Redis                                   | `localhost:6379`                                      |
| Elasticsearch                           | `localhost:9200`                                      |
| ClickHouse                              | `localhost:8123`                                      |
| [Mailpit](https://mailpit.axllent.org/) | `localhost:1025` (SMTP), `localhost:8025` (web inbox) |

### 4. Set up the databases

In a second terminal, create the Minecraft metadata tables:

```sh
cd apps/meta-generator
cargo run -p meta-generator -- migrate
```

Then create the main database and load the seed data:

```sh
cd ../labrinth
../../scripts/reset-db.sh
```

:::caution
`reset-db.sh` deletes everything in your main local database before recreating it. You can run it again whenever you want a clean start.
:::

### 5. Run the API

In `apps/labrinth`, run:

```sh
cargo run -p labrinth
```

The API will be available at `http://localhost:8000`.

## Using your local API

To use the website or app with your local API, copy `.env.local` instead of `.env.prod` when following the [website](/contributing/knossos/) or [app](/contributing/theseus/) guide.

The seed data includes an admin account:

- Email: `admin@modrinth.invalid`
- Password: `admin`

For direct API requests, use its token:

```sh
curl -H "Authorization: Bearer mra_admin" http://localhost:8000/v2/user
```

If you edit the PostgreSQL database directly and don't see your changes, clear the Redis cache:

```sh
docker exec labrinth-redis redis-cli flushall
```

## Configuration

The API reads its configuration from `.env`. See [`.env.local`](https://github.com/modrinth/code/blob/main/apps/labrinth/.env.local) for example values and [`src/env/mod.rs`](https://github.com/modrinth/code/blob/main/apps/labrinth/src/env/mod.rs) for every variable and its default.

<details>
<summary>Common .env variables & command line options</summary>

#### Basic configuration

- `RUST_LOG`: What to log, such as `info,sqlx::query=warn`
- `SITE_URL`: The URL of the website
- `CDN_URL`: The public base URL for uploaded files
- `BIND_ADDR`: The address the API listens on
- `DATABASE_URL`: The URL of the main PostgreSQL database
- `MINECRAFT_META_DATABASE_URL`: The URL of the Minecraft metadata PostgreSQL database
- `REDIS_URL`: The URL of the Redis instance
- `ELASTICSEARCH_URL`: The URL of the Elasticsearch instance used for search
- `CLOUDFLARE_INTEGRATION`: Whether the API is running behind Cloudflare

#### File storage

- `STORAGE_BACKEND`: Either `local` (default) or `s3`
- `MOCK_FILE_PATH`: Where `local` storage saves files. Defaults to `/tmp/modrinth`
- `S3_PUBLIC_*` and `S3_PRIVATE_*`: Settings for the public and private `s3` buckets

#### Email

- `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`: The SMTP server and its credentials
- `SMTP_TLS`: One of `none`, `opportunistic_start_tls`, `requires_start_tls` or `tls`

#### Command line options

Pass these after `--`, such as `cargo run -p labrinth -- --no-background-tasks`.

- `--no-background-tasks`: Don't run scheduled background tasks
- `--no-migrations`: Don't run migrations on startup
- `--run-background-task <task>`: Run one background task and exit. For example, `index-search` rebuilds the search index

</details>

## Ready to open a PR?

Before opening a pull request, run these in `apps/labrinth`:

- `cargo fmt --all` to format your code.
- `cargo clippy --all-targets` to check for problems. Warnings fail CI.
- `cargo sqlx prepare -- --tests` if you've changed any SQL queries.

If `cargo sqlx prepare` says "no queries found", check that your `sqlx-cli` version matches the `sqlx` version in the workspace's `Cargo.toml`.

[Modrinth API]: https://github.com/modrinth/code/tree/main/apps/labrinth
