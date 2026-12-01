---
title: 'Sandboxing: A safer way to play with mods'
summary: We need your help testing our new safety feature with your mods.
date: 2026-12-01T12:00:00+00:00
authors: [BLF3MwX8, xSQqYYIN, bOHH0P9Z, AJfd8YH6]
---

Hey everyone,

Malicious mods have been a problem for as long as modding has been around. While we extensively review content on Modrinth, no review process is perfect, and we don't want your safety to depend solely on where you download your mods. To provide an additional layer of protection, we've introduced sandboxing in Modrinth App, which limits what mods can access on your computer.

We want this protection to extend beyond Modrinth App, so we've made our [sandboxing crate available here](https://github.com/modrinth/code/tree/main/packages/modrinth-sandbox) for other launchers to experiment with. Once we're completely happy with how it works, we plan to work with a handful of launchers to help them implement it as well.

### We need your help testing

Before enabling sandboxing by default, we need to find compatibility issues. If you're a creator, please enable sandboxing in Modrinth App and test your mods in-game. Make sure to test the individual features of your project and not just whether the game launches.

If you run into any issues, let us know in the #sandboxing channel on our [Discord](https://discord.modrinth.com). We'll work with you to either support your use case or find an alternative implementation that works within the sandbox.

### TL;DR

- Sandboxing limits what Minecraft and mods can access on your computer.
- It's disabled by default for the initial release.
- Please enable it, test your projects, and report issues.
- Sandboxing crate: [modrinth-sandbox](https://github.com/modrinth/code/tree/main/packages/modrinth-sandbox)
- For more technical details about how our sandboxing works under the hood, [check out this article](https://support.modrinth.com/en/articles/18689719-sandboxing-technical-details).

## What is sandboxing?

Sandboxing is a security feature in Modrinth App that limits what Minecraft and mods can access on your computer.

When you run an instance, you're allowing Minecraft and any mods you've installed to run code on your computer. This means a malicious mod could access your personal files, steal your account credentials, or make unwanted changes to your system.

While we have a content review process to help prevent malicious mods from being distributed on Modrinth, the sandbox is designed to provide an additional layer of protection.

## How does sandboxing work?

Modrinth's sandbox uses features of your operating system (Windows, macOS, Linux) to restrict what Minecraft can do on your computer. It's designed to be as permissive as possible while still protecting your system. An instance running with the sandbox enabled can still make network requests, interact with devices (mouse, keyboard, controllers, etc.), and access the files required for Minecraft to run.

The main restriction is around which files and folders on your computer the instance can access. This is limited to files required for Minecraft to run, certain system files, and anything else you explicitly allow. This means that a mod may be able to read your modpack's config files, but not your Discord files to steal your token.

## When should I use sandboxing?

Eventually, we'd like to have the sandbox enabled for all instances, regardless of whether the content is published on Modrinth or comes from somewhere else. However, it will take some time and work to ensure the majority of mods work out of the box with the sandbox enabled.

For now, the sandbox is disabled by default for all instances. We encourage you to enable it and see how it impacts the mods installed on your instance.

## Managing your sandbox settings

You can configure the sandbox globally in Modrinth App's settings. This includes when the sandbox is enabled and any additional permissions you'd like your instances to have, such as access to specific files or folders on your computer.

<div class="video-wrapper mb-8">
	<video autoplay loop muted playsinline aria-label="Customizing the sandboxing settings for an instance in Modrinth App, then confirming the risks shown in the Disable the sandbox dialog.">
		<source src="/news/article/sandboxing/settings.webm" type="video/webm" />
	</video>
</div>

You can also override these settings on a per-instance basis in your instance settings. For example, you might want to enable the sandbox for a particular instance containing mods from outside Modrinth.

## Compatibility and troubleshooting

Some mods may not work as expected with the sandbox enabled. If Minecraft fails to launch or a specific feature of a mod isn't working in-game, your instance logs are the first place to look to see what's going wrong (e.g. a mod attempting to access a folder outside of the instance).

We also recommend being extremely cautious of anyone asking you to disable the sandbox or grant additional permissions, even if it's a friend or a mod author you trust. Both accounts and projects can be compromised, and this is one way someone could try to get around the protections provided by the sandbox. While there are legitimate reasons why a mod might require additional permissions, you should make sure you understand why it needs them before granting access.

## Frequently asked questions

<details>
<summary>Does sandboxing affect Minecraft's performance?</summary>

Sandboxing does not use heavy virtualization, instead relying on lightweight mechanisms provided by the operating system. The sandbox should result in almost zero performance impact on the game.

</details>

<details>
<summary>Does sandboxing prevent all malware?</summary>

Sandboxing can't prevent all malicious behaviour, and it is possible for malware to find escapes or bypasses to the sandbox. You should still be careful when downloading mods from untrustworthy sources like Discord DMs or suspicious websites.

</details>

<details>
<summary>Can sandboxed mods access my Minecraft account?</summary>

Sandboxed mods can still perform many operations on your Minecraft account, like logging in to servers, reporting players, or changing your skin, cape, or username. However, sandboxed mods cannot perform sensitive operations like changing your password or deleting your account.

</details>

<details>
<summary>How do I know if sandboxing is breaking mods in my instance?</summary>

The most common tell is a mod reporting that a file can't be accessed, that a file which should be accessible is missing, or that another program like Steam or Discord isn't running when it is. Mods should be designed to gracefully report any permission issues to the user, but some mods may silently break or crash instead. Depending on the nature of the error, you should contact either Modrinth support or the developer of the mod.

</details>

<details>
<summary>Does sandboxing work the same way across Windows, macOS, and Linux?</summary>

Sandboxing uses different mechanisms across various platforms. That said, we've tried to make sure the sandboxing behaviour is roughly consistent across all of them.

</details>
