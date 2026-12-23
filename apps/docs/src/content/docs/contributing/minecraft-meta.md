---
title: Minecraft metadata (meta-generator)
description: Guide to Modrinth's Minecraft metadata generator and shared models
---

Modrinth's `meta-generator` collects metadata for Minecraft and mod loaders, then publishes it as static files that are:

- Fast to serve and easy to cache
- Easy for launcher developers to query and use
- Versioned, so updates don't break existing launchers

The code is part of our [monorepo](https://github.com/modrinth/code):

- `apps/meta-generator`: The generator
- `packages/minecraft-meta-model`: Shared metadata models
- `packages/minecraft-meta-manifest`: Manifest types

## Setup

Follow steps 1 to 3 of the [API guide](/contributing/labrinth/#setup) to install the prerequisites and start the local services. Then create the storage buckets from the workspace root folder:

```sh
docker compose run --rm minecraft-meta-s3-init
```

## Run the generator

In `apps/meta-generator`, import metadata from its original sources, then export the manifests:

```sh
cargo run -p meta-generator -- import
cargo run -p meta-generator -- export
```

To work with specific sources, add their flags before the command, such as `-- --fabric --quilt import`.

See the [README](https://github.com/modrinth/code/blob/main/apps/meta-generator/README.md) for how the generator works.

## Ready to open a PR?

Before opening a pull request, run `cargo fmt --all` and `cargo clippy -p meta-generator --all-targets`. Warnings fail CI.
