<p align="center">
  <img src="data/icons/hicolor/scalable/apps/net.dunevent.Islands.svg" width="128" alt="Islands icon">
</p>

# Islands

A tortoise-placing logic puzzle for GNOME and Phosh, built with Rust and libadwaita

Put one tortoise on every island. Each row and each column holds exactly one tortoise, and no two tortoises may sit on neighboring blocks, not even diagonally. Every puzzle has exactly one answer, and every step can be worked out from what is already on the board, so you never have to guess.

## Screenshots

<p align="center">
  <img src="docs/screenshots/game.png" height="600" alt="A 7×7 puzzle in progress">
  <img src="docs/screenshots/hint.png" height="600" alt="A hint explaining the next step in dark mode">
  <img src="docs/screenshots/check.png" height="600" alt="A broken rule drying out the grass">
  <img src="docs/screenshots/help.png" height="600" alt="The How to Play dialog">
  <img src="docs/screenshots/solved.png" height="600" alt="A solved 9×9 puzzle">
</p>

<p align="center">
  <img src="docs/screenshots/wide.png" width="800" alt="A puzzle in a wide desktop window">
</p>

## Features

### Endless puzzles

- A fresh puzzle generated whenever you want one
- Boards from 6×6 to 9×9
- Every puzzle has a single solution and needs no guessing
- Rotated and mirrored copies of puzzles you have solved are skipped
- Every puzzle has a seed you can share, so a friend can play the same one

### Honest help

- Hints explain the next step in plain words and select the block it is about
- A misplaced tortoise or misplaced twigs are flagged before anything else
- When a rule is broken, the grass dries out where it happens and the message area says what is wrong
- Error highlighting can be turned off, and twigs can be placed automatically on every block a tortoise rules out
- Unlimited undo and redo, and a restart that keeps your moves on the redo stack

### Phone and desktop

- Built for phone screens first: tap to cycle a block through twigs, a tortoise, and empty
- Right-click on a desktop, or play entirely from the keyboard
- Every block is a labeled control for screen readers
- Follows the system light and dark style
- Your puzzle in progress is saved when you close the window

## Installing

### Flatpak (recommended)

| <a href="https://ajdunevent.github.io/AJHub/"><picture><source media="(prefers-color-scheme: dark)" srcset="https://ajdunevent.github.io/AJHub/badges/button-dark.svg"><img src="https://ajdunevent.github.io/AJHub/badges/button-light.svg" alt="AJHub, published with FrogPak" height="48"></picture></a> | <a href="https://furihub.github.io/repo/"><picture><source media="(prefers-color-scheme: dark)" srcset="https://furihub.github.io/repo/badges/button-dark.svg"><img src="https://furihub.github.io/repo/badges/button-light.svg" alt="FuriHub, published with FrogPak" height="48"></picture></a> |
| --- | --- |
| x86_64 & aarch64 | aarch64 only |

### Building from source

Flatpak builds use `build-aux/dev.sh`, which asks for the architecture, the output, and the build profile.

To run straight from the source tree, you need GTK 4.14 and libadwaita 1.5 or newer:

```sh
cargo run
cargo test
```

`cargo test` checks the puzzle generator: every generated puzzle has one solution, deduction alone reaches it, and the hints can finish it.

## AI Disclaimer

This project has relied extensively on AI-assisted development, primarily Anthropic's Claude (various models), under human direction and manual testing.

### Contribution Profile

```
Phase                    Human █                  ░ AI
───────────────────────────────────────────────────────
Requirements & Scope      100% ████████████████████  0%
Architecture & Design      65% █████████████░░░░░░░ 35%
Implementation             15% ███░░░░░░░░░░░░░░░░░ 85%
Testing                    85% █████████████████░░░ 15%
Documentation              25% █████░░░░░░░░░░░░░░░ 75%
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

The hint icon is “lightbulb-modern” by Jakub Steiner from the GNOME icon-development-kit, CC0.
