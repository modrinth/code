---
title: Getting started
description: How can I contribute to Modrinth?
---

Every public-facing aspect of Modrinth, including everything from our [API][api] and [website][website] to our [Gradle plugin][gradle-plugin] and [app][app], is released under free and open source licenses on [GitHub]. As such, we love contributions from community members! Before proceeding to do so, though, there are a number of things you'll want to keep in mind throughout the process, as well as some details specific to certain projects.

## Get vouched first!

New contributors need a maintainer to vouch for them before opening a pull request, or it will be closed automatically. To get vouched, open a [vouch request](https://github.com/modrinth/code/issues/new?template=6-vouch-request.yml) saying what you want to change and why.

You don't need to be vouched for to report bugs or suggest features. See [CONTRIBUTING.md](https://github.com/modrinth/code/blob/main/CONTRIBUTING.md) for the full process, including our stance on AI.

## Development

If you wish to contribute code to a specific project, here's the place to start. Most of Modrinth is written in the [Rust language](https://www.rust-lang.org), but some things are written in other languages/frameworks like [Nuxt](https://nuxt.com) or Java.

Most of Modrinth's code is in our monorepo, which you can find [here](https://github.com/modrinth/code). Our monorepo is powered by [Turborepo](https://turborepo.dev).

Follow the project-specific instructions below to get started:

- [Website (`frontend`)](/contributing/knossos)
- [App (`app`)](/contributing/theseus)
- [Gradle plugin (`minotaur`)](/contributing/minotaur)
- [API (`labrinth`)](/contributing/labrinth)
- [Minecraft metadata (`meta-generator`)](/contributing/minecraft-meta)
- [Docs (`docs`)](/contributing/docs)

Once you're set up, see [Frontend work](/contributing/frontend-work/) for the conventions to follow on the website and app.

[Discord]: https://discord.modrinth.com
[GitHub]: https://github.com/modrinth
[website]: https://github.com/modrinth/code/tree/main/apps/frontend
[api]: https://github.com/modrinth/code/tree/main/apps/labrinth
[app]: https://github.com/modrinth/code/tree/main/apps/app
[gradle-plugin]: https://github.com/modrinth/minotaur

## Contribution guidelines

These guidelines apply to all Modrinth projects. Following them will help your contributions get reviewed and merged smoothly.

### Keep pull requests small and focused

We strongly encourage small, focused pull requests over large, sweeping changes. Bug fixes, QOL improvements, and other incremental contributions are much easier to review and more likely to be merged quickly. If you're looking for something to work on, check out the [GitHub issues](https://github.com/modrinth/code/issues) tab for open tasks and known bugs.

### Pull request descriptions

Every PR should include a clear description of what it does. Briefly explain what was added, updated, or fixed, and provide any relevant context for reviewers. If your PR fixes or relates to an existing issue, reference the issue number in the description (e.g., `Fixes #1234`) as this helps maintain traceability and automatically closes issues when the PR is merged.

If you use AI to generate a pull request description we will automatically close your pull request and subsequently denounced from the vouch list. We will not waste time reading something you cannot put an effort into writing.

### Pull request titles

Make sure the title starts with a semantic prefix:

- **feat**: A new feature
- **fix**: A bug fix
- **devex**: Improves developer experience
- **refactor**: A code change that neither fixes a bug nor adds a feature
- **style**: Changes that do not affect the meaning of the code (white-space, formatting, missing semi-colons, etc)
- **docs**: Documentation only changes
- **chore**: Other changes that don't modify src or test files
- **revert**: Reverts a previous commit
- **perf**: A code change that improves performance
- **test**: Adding missing tests or correcting existing tests
- **build**: Changes that affect the build system or external dependencies
- **ci**: Changes to our CI configuration files and scripts

## Things to keep in mind

Here are some tips and reminders to help you in your contribution.

### Consult people on Discord

There are a number of reasons to want to consult with people on our [Discord] before making a pull request. For example, if you're not sure whether something is a good idea or not, if you're not sure how to implement something, or if you can't get something working, these would all be good opportunities to create a thread in the `#development` forum channel.

If you intend to work on new features, to make significant codebase changes, or to make UI/design changes, please open a discussion thread first to ensure your work is put to its best use. If you still need to be vouched for, link the thread in your vouch request.

### Don't get discouraged

At times, pull requests may be rejected or left unmerged for a variation of reasons. Don't take it personally, and don't get discouraged! Sometimes a contribution just isn't the right fit for the time, or it might have just been lost in the mess of other things to do. Remember, the core Modrinth team are often busy, whether it be on a specific project/task or on external factors such as offline responsibilities. It all falls back to the same thing: don't get discouraged!

### Code isn't the only way to contribute

You don't need to know how to program to contribute to Modrinth. Quality assurance, supporting the community, coming up with feature ideas, and making sure your voice is heard in public decisions are all great ways to contribute to Modrinth. If you find bugs, reporting them on the appropriate issue tracker is your responsibility; however, remember that **potential security breaches and exploits must instead be reported in accordance with our [security policy](https://modrinth.com/legal/security).**
