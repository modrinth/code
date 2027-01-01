---
title: Frontend work
description: Where code goes and what to follow when working on Modrinth's frontends
---

This page covers the conventions for working on the Modrinth website and app. If you haven't got them running yet you should start with the setup guide for the [website](/contributing/knossos/) or [app](/contributing/theseus/).

Both are built with Vue and Tailwind CSS. The website uses [Nuxt](https://nuxt.com) while the app runs in a [Tauri](https://tauri.app) webview/webkit window.

## Where do i made my edits?

| Project               | What it's for                                           |
| --------------------- | ------------------------------------------------------- |
| `apps/frontend`       | Pages and components that only the website needs        |
| `apps/app-frontend`   | Pages and components that only the app needs            |
| `packages/ui`         | Components and pages shared between the website and app |
| `packages/api-client` | Requests to Modrinth's APIs                             |
| `packages/assets`     | Icons, colors, illustrations and global styles etc.     |

**The app's frontend is currently moving to a new folder structure.** Put any new additional implementation in the [new structure](https://github.com/modrinth/code/blob/main/standards/frontend/app-frontend/APP_FRONTEND_STRUCTURE.md) format even if related areas haven't changed.

## Building UI

Check `packages/ui` for an existing component before making a new one! Most if not all components have storybook stories you can view with:

```sh
pnpm storybook
```

You should also take a read through the frontend standards folder!

## Before you open a PR

Please make sure you've ran prepr commands! It will solve 75% of the CI issues you will probably have when you open your pull request.

```sh
pnpm prepr:frontend
```

Then follow the [contribution guidelines](/contributing/getting-started/#contribution-guidelines) for your PR's title and description.
