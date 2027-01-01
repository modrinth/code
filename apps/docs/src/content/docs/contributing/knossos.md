---
title: Modrinth Website (frontend)
description: Guide for contributing to Modrinth's frontend
---

The [Modrinth website] is a [Nuxt](https://nuxt.com) frontend. It's part of our [monorepo](https://github.com/modrinth/code), in the `apps/frontend` directory.

## Setup

### 1. Install prerequisites

- [Node.js](https://nodejs.org) 24.15 or later
- [pnpm](https://pnpm.io)

### 2. Install dependencies & set up .env

- Clone [`https://github.com/modrinth/code`](https://github.com/modrinth/code) and run `pnpm install` in the workspace root folder.
- In `apps/frontend`, copy one of these files into a new `.env` file:
  - `.env.prod` uses Modrinth's production API. We recommend this for basic work.
  - `.env.staging` uses Modrinth's staging API.
  - `.env.local` uses a [local API](/contributing/labrinth/).

### 3. Run the website

- Run `pnpm web:dev` in the workspace root folder. The website will be available at `http://localhost:3000` with hot reloading.

## Ready to open a PR?

Before opening a pull request, run `pnpm prepr:frontend:web` in the workspace root folder. If you've changed any shared packages, such as `packages/ui`, run `pnpm prepr:frontend:lib` too.

[Modrinth website]: https://github.com/modrinth/code/tree/main/apps/frontend
