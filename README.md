<p align="center"><img src="ui/logo.svg" width="72" alt=""></p>
<h1 align="center">Skill Hunter</h1>
<p align="center">All your AI skills in one place. See what each one makes, find the right one, and let every AI tool on your PC use the same library.</p>
<p align="center"><b><a href="https://github.com/PrakalTech/skill-hunter/releases/latest">Download for Windows</a></b> · Free · <a href="LICENSE">MIT License</a> · Made by <a href="https://github.com/PrakalTech">Prakal</a></p>

![The gallery, with a card for each skill](docs/feed.png)

A skill is a folder of instructions that teaches an AI tool to do one job well. If you collect them from GitHub, YouTube and Instagram, you soon forget what half of them do. Skill Hunter shows them as pictures, keeps your own notes on them, and hands them to Claude, Codex, Antigravity and others.

## Install

1. Open the [latest release](https://github.com/PrakalTech/skill-hunter/releases/latest) and download the file that ends in `setup.exe`.
2. Open it. Windows shows **Windows protected your PC**, because the file is new and has no paid certificate. Press **More info**, then **Run anyway**.
3. Skill Hunter opens and shows the skills you already have. Press **Connect** to add it to your AI tools, then restart those tools.

It needs Windows 10 or 11 (64-bit). No administrator password, and no Python or Node.js. Backup also needs [Git](https://git-scm.com/downloads/win), and demo clips need [ffmpeg](https://ffmpeg.org).

<details><summary>Check the file before you open it</summary>

Every release is built by GitHub from the source in this repository, not on someone's own PC. With the [GitHub command line tool](https://cli.github.com) you can prove that for the file you downloaded:

```sh
gh attestation verify Skill-Hunter-1.0.1-setup.exe --repo PrakalTech/skill-hunter
```

Or compare its checksum with `SHA256.txt` in the release:

```powershell
Get-FileHash .\Skill-Hunter-1.0.1-setup.exe
```

</details>

## What it does

| | |
| --- | --- |
| **Find** | Type what you want to make, such as "cut my stream into reels". Each result says why it was found. |
| **Use** | Copy a ready prompt with blanks to fill in, or chain skills into a recipe and copy the whole thing. |
| **Remember** | Write why you saved a skill. Your remark is searchable and your AI tools can read it. |
| **Add** | Paste a link and look inside first: its scripts, the websites it contacts, the programs it needs. Then install it or leave it. |
| **Discover** | Search skills.sh and GitHub from inside the app. Keep links from videos for later. |
| **Back up** | Every skill goes to a private repository on your own GitHub. A new PC gets everything back with one button. |
| **Tidy** | Find damaged skills, missing programs and skills you never use. Let a skill rest without removing it. |
| **Share** | Send a pack file, a picture of a skill, or a web page with your favourites. |

| A skill's page | AI tools |
| --- | --- |
| ![A skill's page](docs/skill.png) | ![The AI tools page](docs/tools.png) |

<details><summary>Look inside, and the light theme</summary>

![Looking inside a skill before installing it](docs/look.png)
![Light theme](docs/light.png)

</details>

## Works with

Claude (Claude Code and the desktop app), Codex, Antigravity, Cursor, GitHub Copilot in VS Code, OpenCode and Devin Desktop. **AI tools** in the app connects each one with a button, shows the exact change first, and keeps a copy of the old settings file. Any other tool that accepts a local MCP server works too: the page shows what to paste.

Then talk to it in your own words:

- "Install this skill and save it in Skill Hunter. I will use it for tournament intros."
- "Which of my skills can make a vertical reel?"
- "Read my storyboard skill from Skill Hunter and use it for this script."

The connector gives the tool its own instructions, so you never have to explain the app. AI tools can add and change cards. Only you can delete.

<details><summary>What the connector offers</summary>

| Tool | What it does |
| --- | --- |
| `find_skills` | Finds skills by what they make, their tags or your remarks |
| `read_skill` | Hands over the instructions of a skill, also when that AI tool does not have it installed |
| `save_skill` | Sets the category, description, example prompt, tags and your remark |
| `list_categories`, `create_category`, `create_pack` | Keeps the library in order |
| `attach_demo` | Puts a clip or picture on the card |
| `find_new_skills`, `look_inside`, `install_skill` | Searches online, shows what is inside, and installs after your yes |
| `waiting_skills` | Lists skills that still need a description or a remark |
| `backup_status` | Says whether everything is backed up |

To add it by hand, use the path of the program in your own user folder:

```powershell
claude mcp add --scope user skill-hunter -- "$env:LOCALAPPDATA\Skill Hunter\skill-hunter-connector.exe"
```

</details>

## Your data and your safety

- There is no account and no tracking. Your library is one folder, `Skill Hunter` in your user folder. Updating or removing the app leaves it alone.
- The app goes online only to look for a new version of itself, and when you search, install, check for updates or use the backup.
- Nothing from a skill is run while you look inside. The check for risky parts helps, but it is not a promise. Only install from makers you trust.
- The backup must be private: that is checked before every upload. Files that look like they hold a password or key are left out.
- Skill Hunter never sees your GitHub password. It uses the sign-in that Git keeps on your PC.
- The app's page answers only your own PC, and refuses requests from websites.

Found a security problem? Please report it [privately](https://github.com/PrakalTech/skill-hunter/security/advisories/new).

## Questions

**My AI tool does not know Skill Hunter.** Close the tool completely and open it again. It reads its connectors when it starts.

**Where did the window go?** Closing it keeps Skill Hunter next to the clock, so backups go on. Quit is in that icon's menu.

**How do I remove it?** Windows Settings, Apps, Skill Hunter. Its entry is also taken out of your AI tools. Your skills and your library stay.

**Mac or Linux?** Not yet. The code is written with them in mind, but nobody has tested it there.

## For developers

You need a current version of [Rust](https://rustup.rs).

```sh
git clone https://github.com/PrakalTech/skill-hunter.git
cd skill-hunter
cargo run -p skill-hunter-core --example serve   # the screens in your browser
cargo test --workspace
```

| Folder | What is in it |
| --- | --- |
| `core/` | Finding skills, search, installing, backup, and the local server |
| `connector/` | The MCP server that AI tools start |
| `app/` | The window, the icon next to the clock, updates and the setup file (Tauri) |
| `ui/` | The screens: plain HTML, CSS and JavaScript, no build step |

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to build the setup file and what a good change looks like. The older Python version is kept under the tag [`v0.2.0`](https://github.com/PrakalTech/skill-hunter/tree/v0.2.0).

## License

[MIT](LICENSE) © 2026 Prakal. Fonts, logos and libraries keep their own licences, listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Skill Hunter is an independent project. It is not made or endorsed by Anthropic, OpenAI, Google or any other company named here.
