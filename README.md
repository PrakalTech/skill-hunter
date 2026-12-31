<p align="center"><img src="web/logo.svg" width="72" alt=""></p>
<h1 align="center">Skill Hunter</h1>
<p align="center">A local gallery for your Claude skills. See what each one makes, note why you saved it, and find it again later.</p>
<p align="center"><a href="LICENSE">MIT License</a> · Python 3.9+ · Nothing to install · Made by <a href="https://github.com/PrakalTech">Prakal</a></p>

![Skill Hunter feed](docs/feed.png)

If you collect skills from GitHub and YouTube, you soon forget what half of them do. Skill Hunter reads your skills folder and turns it into a visual feed you can scroll, search and annotate.

> **Early version (0.2.0).** The gallery and the Claude connector work. Adding skills from the app's own form, pack files and update checks have screens but do not work yet. See [Roadmap](#roadmap).

## What it does

- **Visual feed.** Every skill gets a card with an animated cover. Hover to play it.
- **Reads your skills by itself.** It finds each `SKILL.md` in `~/.claude/skills`, takes the description and picks a category.
- **Stays up to date.** Install a skill and its card appears within a few seconds, marked New. Remove one and its card stays, marked Missing, with your remarks.
- **Claude can file skills for you.** Say "store this in Skill Hunter for my stream intros" and Claude adds the category, your note and a demo.
- **Remarks.** Write down why you saved a skill and where you used it.
- **One place per skill.** A skill sits in a category or in a pack, never in both, so nothing shows up twice.
- **Search, sort and favourites.** Press `/` to search names, descriptions and your own remarks.
- **Six app themes.** Graphite, Black, Slate, Moss, Cocoa and Light.

| Skill page | Settings and themes |
| --- | --- |
| ![Skill page](docs/skill.png) | ![Settings](docs/settings.png) |

<details><summary>Light theme</summary>

![Light theme](docs/light.png)

</details>

The screenshots use a hand-written library, so their text and tags are richer than what a first scan gives you.

## Start it

You need [Python 3.9 or newer](https://www.python.org/downloads/). There are no packages to install.

1. Download this repository (**Code > Download ZIP**) and unzip it, or clone it:
   ```sh
   git clone https://github.com/PrakalTech/skill-hunter.git
   ```
2. On Windows, double-click `Start Skill Hunter.bat`. On macOS or Linux, run this in the folder:
   ```sh
   python3 server.py --open
   ```
3. The gallery opens at http://127.0.0.1:4747. Leave it open: new skills show up by themselves.

It is developed and tested on Windows 11. macOS and Linux should work but have not been tested.

## Connect Claude

The connector is a small local MCP server, `connector.py`. It has nothing to install and makes no internet requests. Add it to Claude Code once, with your own paths:

```sh
claude mcp add --scope user skill-hunter -- python "D:/Skill Hunter/connector.py"
```

The **Claude connector** page in the app shows this command with the right paths filled in. Start a new Claude session afterwards, then talk to it in your own words:

- "Install this skill and save it in Skill Hunter under Motion graphics. I will use it for tournament intros."
- "Make a new category called Discord bots in Skill Hunter."
- "Which of my skills can make a vertical reel?"

| Tool | What it does |
| --- | --- |
| `find_skills` | Finds installed skills by what they make, their tags or your notes |
| `list_categories` | Lists categories and packs |
| `create_category` | Adds a category |
| `save_skill` | Sets a skill's category, note, tags, example prompt and source link |
| `attach_demo` | Puts a clip or picture on the card. Clips are cut to 12 seconds and need [ffmpeg](https://ffmpeg.org) |
| `create_pack` | Makes a pack, or adds skills to one |

The connector files skills that are already installed; Claude does the installing itself. There is no tool that deletes anything, and a new note is added below your old one unless you ask to replace it. The gallery does not have to be open. If it is, changes show up within a few seconds.

## Use other skill folders

Create `library/config.json` and list them:

```json
{ "folders": ["D:/my-skills", "~/work/skills"] }
```

Each folder should contain one subfolder per skill, with a `SKILL.md` inside. For more control, use an object instead of a path:

```json
{ "folders": [{ "path": "D:/plugins", "name": "Plugins", "pattern": "*/skills/*/SKILL.md", "hide": ["big-pack/*"] }] }
```

`pattern` says where the `SKILL.md` files are. `hide` leaves out skills whose folder matches. Changes to this file show up by themselves too.

## Write your own card

A card's text comes from the skill's own description. To replace any part of it, add `library/cards/<skill-name>.json`. Every field is optional:

```json
{
  "what": "One line about what it makes",
  "cat": "motion",
  "tags": ["reels", "titles"],
  "when": ["You need an intro in a hurry"],
  "prompt": "Use neon-titles to make a 5 second intro",
  "source": "https://github.com/someone/neon-titles"
}
```

| Environment variable | What it changes | Default |
| --- | --- | --- |
| `SKILL_HUNTER_PORT` | Port of the local page | `4747` |
| `SKILL_HUNTER_LIBRARY` | Where your remarks, packs and settings are saved | `library/` |

## Your data

- Everything stays on your PC. The app makes no internet requests and has no tracking. If you connect Claude, it can read your cards and notes when it uses the connector.
- The server only answers your own computer, and refuses requests from other websites.
- Skill folders are only read, never changed.
- Your remarks, favourites, categories and packs are saved in `library/state.json`. `library/known.json` remembers the skills it has seen. Git ignores that folder, so a pull never touches it.

## Roadmap

- [x] Gallery, search, remarks, categories, packs and themes
- [x] Live library: new skills appear without a reload
- [x] Claude connector (MCP): tell Claude "store this in Skill Hunter for this purpose" and it files the skill with a note
- [ ] `.skillpack` files to share a set of skills with friends
- [ ] Demo clips added from the app's own form
- [ ] Update check from GitHub releases

## Project layout

```
server.py      Local web server (Python standard library only)
connector.py   Claude connector: a local MCP server
store.py       Safe saving, shared by the server and the connector
scanner.py     Finds skills and turns each SKILL.md into a card
web/           The interface: plain HTML, CSS and JavaScript, no build step
tests/         python -m unittest discover tests
library/       Your own data, created on first save and never committed
```

Bug reports and pull requests are welcome. Please run the tests before you open one.

## Credits

Designed and developed by **Prakal** ([@PrakalTech](https://github.com/PrakalTech)).

Fonts: [Instrument Sans](https://github.com/Instrument/instrument-sans) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), both under the SIL Open Font License.

## License

[MIT](LICENSE) © 2026 Prakal. The bundled fonts keep their own licence, listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Skill Hunter is an independent project, not made or endorsed by Anthropic.
