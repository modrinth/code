---
title: Modrinth App (app)
description: Guide for contributing to Modrinth's desktop app
---

The [Modrinth App] is the launcher that lets users play any mod or modpack on Modrinth. It uses [Tauri](https://tauri.app) with a Rust backend and a Vue frontend.

## Setup

### 1. Install prerequisites

- [Node.js](https://nodejs.org) 24.15 or later
- [pnpm](https://pnpm.io)
- [Rust](https://www.rust-lang.org/tools/install)
- [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
- A Java Development Kit (JDK), such as [Eclipse Temurin](https://adoptium.net)

### 2. Install dependencies & set up .env

- Clone [`https://github.com/modrinth/code`](https://github.com/modrinth/code) and run `pnpm install` in the workspace root folder.
- In `packages/app-lib`, copy one of these files into a new `.env` file:
  - `.env.prod` uses Modrinth's production API. We recommend this for basic work.
  - `.env.staging` uses Modrinth's staging API.
  - `.env.local` uses a [local API](/contributing/labrinth/).

### 3. Run the app

- Run `pnpm app:dev` in the workspace root folder.
- If you encounter an "Unable to initialise GTK" error on Linux, try running `pnpm run dev` within the `apps/app` folder rather than the workspace root command. If this doesn't work, use a VM with Windows and repeat these steps.
- If you get issues with being unable to find a display, and you're running the dev env inside a container (e.g. an Arch dev container on a non-Arch host), run `xhost +local:` to allow it to bind to an X11/Xwayland socket.

## Architecture

The app is split into three parts:

- `apps/app-frontend`: The Vue frontend
- `packages/app-lib`: The Rust library holding the app's core logic
- `apps/app`: The Tauri app, which wraps the library and frontend

The app stores its data in an SQLite database called `app.db`, inside its data directory. Set the `THESEUS_CONFIG_DIR` environment variable to use a different directory.

### Changing SQL queries

SQL queries are checked against saved metadata when the app is built. After changing a query or adding a migration, regenerate that metadata using a scratch database. You'll need the [sqlx CLI](/contributing/labrinth/#1-install-prerequisites).

```sh
cd packages/app-lib
export DATABASE_URL="sqlite:///tmp/modrinth-app-sqlx.db"
cargo sqlx database setup
cargo sqlx prepare
```

Always add a new migration instead of editing an existing one.

## Ready to open a PR?

Before opening a pull request, run these in the workspace root folder:

- `pnpm prepr:frontend:app` if you've changed the frontend.
- `cargo fmt --all` and `cargo clippy -p theseus -p theseus_gui --all-targets` if you've changed any Rust code. Warnings fail CI. Clippy needs the frontend to have been built once, which you can do with `pnpm turbo run build --filter=@modrinth/app-frontend`.

If you've changed any SQL queries, [regenerate the query metadata](#changing-sql-queries) too.

[Modrinth App]: https://github.com/modrinth/code/tree/main/apps/app
