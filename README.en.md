# J Disk Doctor

*[Version française](README.md)*

A terminal application (Rust + Ratatui, mouse-friendly) to **understand, clean up and wisely back up** a Linux developer machine.

> Free up disk space without losing anything that matters.

The interface is available in **English and French**. **[Feature guide, screen by screen](docs/GUIDE.en.md)**. The rest of the detailed documentation (`docs/`, `CONTRIBUTING.md`) is written in French.

## What it does

| Tab | Role |
|---|---|
| **1 Explorer** | Browse the whole disk folder by folder: sizes, dates, and the risk of each known folder (cache, data to check, protected) |
| **2 Treemap** | See at a glance where the space goes |
| **3 Large files** | The largest files, filtered by type, size and age |
| **4 Caches** | Known caches (browsers, npm, pip, Gradle, Android…), with what you lose by removing them |
| **5 Dev** | Projects and their regenerable folders (`node_modules`, `target`…), installed tool versions (nvm, pyenv, Android SDK…) and those no project uses any more |
| **6 Docker** | Images, containers, volumes and build cache, cleaned with the engine's own commands |
| **7 Duplicates** | Identical files and folders, near-identical folders, similar images (`i`), small duplicate files (`f`) |
| **8 Log** | Everything that was moved to the trash or deleted, and how the disk usage evolves |
| **9 Apps** | Installed applications (packages, Flatpak, Snap, games…) and leftovers of uninstalled ones |

**Nothing is deleted without review.** You put items in the **basket** (`Space`), check them (`p`, then `s` to simulate), and they go to the **trash** by default: you can restore them (`c`). Protected items (SSH keys, password stores, system files…) never go to the basket. `jdd` never runs its interface as root, and never connects to the network.

Press `?` in the application for every key; the mouse works everywhere.

## Status

🟢 **First release: 0.1.0** (Linux). What changed from one version to the next: [CHANGELOG.md](CHANGELOG.md) (in French).

- **Done**: the 9 tabs above, the basket, the trash and restoring from it, the log, the settings (light or dark theme, language, exclusions), rules you can extend ([Your own rules](#your-own-rules)), the "disk almost full" alert, and moving to a new machine ([`jdd snapshot` and `jdd restore`](#moving-to-a-new-machine)).
- **Tried** mostly on Ubuntu (ext4, GNOME); the binaries are tried on AlmaLinux 8 and 9, Debian 12, Ubuntu, Alpine and BusyBox, on `x86_64` and `aarch64`; the whole test suite also passes on `aarch64` (emulated, `scripts/essai-tests-arm.sh`). Reading the installed packages (Apps tab, `jdd snapshot --list`) is tried on Debian, Ubuntu, AlmaLinux 9, Fedora, openSUSE, Arch, Alpine, Void and Gentoo (`scripts/essai-distros.sh`). Podman is tried on a real installation (6.2). The formats of rpm-ostree, Flatpak, Nix, Bottles and itch are read from their documentation, not tried on a real machine: feedback is welcome.
- **Coming**: the **macOS** version. The code already builds for macOS, but has not been tried on a real Mac yet: it will come after that trial ([docs/CONTRIBUER-MACOS.md](docs/CONTRIBUER-MACOS.md), in French).

## Installation

Binaries for Linux `x86_64` and `aarch64`, any distribution (glibc 2.28 or newer, or the static musl variant), installed without `sudo` into `~/.local/bin`:

```bash
curl -fsSLO https://github.com/Corasec/j-disk-doctor/releases/latest/download/install.sh
less install.sh              # optional but recommended: read what you run
sh install.sh
```

The install script checks the SHA-256 sum of what it downloads. It speaks English or French, like `jdd` (see [Language](#language)); its options exist under both names (`--update` or `--mise-a-jour`…):

| To | Command |
|---|---|
| Update | fetch the latest `install.sh` (first line above), then `sh install.sh --update` |
| Uninstall | `sh install.sh --uninstall` (the index and settings are kept unless you answer "y") |
| Install for all accounts | `sh install.sh --system` (into `/usr/local/bin`, `sudo` only for the copy) |
| A given version, or force the variant | `sh install.sh --version 0.1.0`, `--musl`, `--gnu`; all options: `sh install.sh --help` |

### From source

With [Rust](https://rustup.rs/) installed:

```bash
git clone https://github.com/Corasec/j-disk-doctor.git && cd j-disk-doctor
cargo install --path .
```

Optional: to copy commands with `C`, install `wl-clipboard` (Wayland) or `xclip` (X11). Without them, `jdd` asks the terminal to copy (OSC 52), which many terminals accept, but not GNOME Terminal and other VTE terminals (`jdd` says so). Then paste with Ctrl+Shift+V in a terminal, Ctrl+V in an editor.

## Usage

```bash
jdd                         # the interface; press r for the first scan
jdd scan                    # scan without the interface
sudo jdd scan --privileged  # also read the areas your account cannot, read-only
jdd check                   # free space of each partition, right now
jdd schedule                # check every hour, scan every week
jdd schedule --status       # what is scheduled
jdd schedule --stop         # remove it all
```

`jdd schedule` installs two systemd timers of your account (no `sudo`, no permanent service): a desktop notification warns when both less than 10% and less than 5 GB are free (adjustable in Settings), and the weekly scan runs at low priority, on AC power only, never while the interface is open. Nothing is scheduled until you ask. Without systemd, `jdd schedule` shows the lines to add to your crontab. Notifications go through `notify-send` (package `libnotify-bin` or `libnotify`), present on most desktops.

### Moving to a new machine

```bash
jdd snapshot --list            # what would be kept, without writing anything
jdd snapshot                   # the archive jdd-snapshot-<machine>-<date>.tar.gz
jdd snapshot --secrets         # with SSH keys and tokens, encrypted with a passphrase
jdd restore <archive>          # on the new machine, step by step
jdd restore <archive> --plan   # only the plan
```

`jdd snapshot` keeps what you need to get your working environment back, without the data: the configuration files, and the list of what is to be reinstalled (packages, Flatpaks and Snaps, git repositories, tools, extensions, Docker images). The archive is readable by you only and opens without jdd (`tar xzf`), with instructions. `jdd restore` shows the plan, then asks before each step; nothing is overwritten (a different file already there first goes to jdd's trash), and you can resume where you stopped. `--script <file>` writes the same plan as an `sh` script, for a machine without jdd. What is kept is set by rules, like the rest (`jdd snapshot --help`).

## Language

`jdd` follows your system language (`LC_ALL`, then `LC_MESSAGES`, then `LANG`): French for `fr…`, English for anything else. To choose it yourself, open the settings (`,`) and change **Display · language**, or write in `~/.config/j-disk-doctor/preferences.toml`:

```toml
[affichage]
langue = "en"   # "auto", "fr" or "en"
```

Keyboard shortcuts are the same in both languages. The keys of the settings file stay in French.

## Your own rules

A rule tells `jdd` what a known folder is: a regenerable cache, data to check, or something never to touch. Add yours in `~/.config/j-disk-doctor/regles/*.toml` (`regles` means rules); they are read at start-up. The field names are in French; the texts are shown as you write them. To show a rule in both languages, add an `[regle.en]` table right after it:

```toml
[[regle]]
id         = "gradle-caches"
nom        = "Caches de Gradle"                   # name
famille    = "Dev"                                # group
chemins    = ["~/.gradle/caches"]                 # paths
risque     = "regenerable"                        # regenerable, a-verifier or protege
c_est_quoi = "Bibliothèques téléchargées."        # what it is
on_perd    = "Rien, sauf du temps."               # what you lose

[regle.en]
nom        = "Gradle caches"
c_est_quoi = "Downloaded libraries."
on_perd    = "Nothing but time."
```

If you write your rules in English only, put the English text directly in the base fields. The full format (paths, `*` and `**` patterns, official commands, security) is described in [docs/REGLES.md](docs/REGLES.md), in French.

## Security

Report a flaw that puts data at risk privately: see [SECURITY.md](SECURITY.md).

## Licence

J Disk Doctor is released under **MIT OR Apache-2.0**, at your option: see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE). Unless stated otherwise, any contribution submitted for inclusion in the project is accepted under both licences, without any additional condition.

The licences of the libraries included in `jdd` come with the published binaries (`LICENCES-TIERCES.md`, produced by `cargo about`).
