---
title: Modrinth Docs (docs)
description: Guide for contributing to Modrinth's developer documentation
---

The [docs] are the site you're looking at right now. They help developers and contributors work with Modrinth's codebase and API. They're part of our [monorepo](https://github.com/modrinth/code), in the `apps/docs` directory.

## Setup

Install [Node.js](https://nodejs.org) 24.15 or later and [pnpm](https://pnpm.io), then run these in the workspace root folder:

```sh
pnpm install
pnpm docs:dev
```

The docs will be available at `http://localhost:4321` with hot reloading.

## Ready to open a PR?

Before opening a pull request, proofread your changes and run `pnpm --filter @modrinth/docs lint` in the workspace root folder.

[docs]: https://github.com/modrinth/code/tree/main/apps/docs
