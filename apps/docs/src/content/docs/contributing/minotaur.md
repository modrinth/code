---
title: Gradle plugin (minotaur)
description: Guide for contributing to Modrinth's Gradle plugin
---

[Minotaur][minotaur] is the Gradle plugin used to automatically publish artifacts to Modrinth. To run your copy of the plugin in a project, publish it to your local Maven with `./gradlew publishToMavenLocal` and add `mavenLocal()` to your buildscript.

Minotaur contains two test environments: `fg` for ForgeGradle and `loom` for Fabric Loom. You can change these to test whatever you're working on, as long as the `modrinth` task in each still works. GitHub Actions only checks the Loom environment on pull requests, so test ForgeGradle yourself if your change affects it. You can use [`act pull_request`](https://github.com/nektos/act) to run the checks locally.

[minotaur]: https://github.com/modrinth/minotaur
