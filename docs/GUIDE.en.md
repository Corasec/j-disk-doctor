# J Disk Doctor guide

*Every feature of `jdd`, screen by screen. [Version française](GUIDE.md).*

The screens in this guide are real captures of `jdd` 0.1.0, in a terminal 120 columns wide and 32 lines high, for an invented user, **ana**: her home folder, projects, photos and Docker engine are made up (`scripts/captures-guide.sh` rebuilds them). Her folder names are French, as on a French system; the interface itself is in English.

## Contents

1. [In short](#in-short)
2. [Install and run](#install-and-run)
3. [The jdd screen](#the-jdd-screen)
4. [First scan and Explorer](#first-scan-and-explorer)
5. [Treemap](#treemap)
6. [Large files](#large-files)
7. [Caches](#caches)
8. [Dev](#dev)
9. [Docker](#docker)
10. [Duplicates](#duplicates)
11. [Applications](#applications)
12. [Basket, simulation, trash](#basket-simulation-trash)
13. [Log and History](#log-and-history)
14. [Help and settings](#help-and-settings)
15. [Commands without the interface](#commands-without-the-interface)
16. [Moving to another machine: snapshot and restore](#moving-to-another-machine-snapshot-and-restore)
17. [Rules, safety, privacy](#rules-safety-privacy)

## In short

`jdd` shows what takes up space on the disk, explains each folder ("what is it, what do you lose, how do you get it back") and offers to clean up **safely**: nothing is deleted directly, everything goes through a basket, a confirmation, then the trash, from which it can be restored. It also prepares the move to a new machine.

Three risk levels show up everywhere:

| Mark | Meaning |
|---|---|
| ● **regen.** | downloads or builds again (cache, build folder) |
| ▲ **check** | may hold data: look before |
| ■ **guarded** | never offered for cleanup (SSH keys, keyrings, browser data, system folders, `jdd` itself) |

## Install and run

```bash
curl -fsSLO https://github.com/Corasec/j-disk-doctor/releases/latest/download/install.sh
less install.sh       # optional: read what you run
sh install.sh         # into ~/.local/bin, no sudo
jdd
```

Linux `x86_64` and `aarch64`, any distribution. Update: `sh install.sh --update`; uninstall: `sh install.sh --uninstall`. `jdd` **never** connects to the network. From source: `cargo install --path .` (see the [README](../README.en.md)).

## The jdd screen

![First start](guide/captures/en/01-accueil.svg)

- **Top**: the state of the index (last scan, total indexed) and the basket; click "Basket" to open it.
- **Tabs** `1` to `9` (or a click); `Tab` / `Shift+Tab` to move between them.
- **Centre**, the list; **right**, the **card** of the selected line: what it is, what you lose, how to get it back.
- **Bottom**, the keys that work here and the last message (`M` reads it in full if it is cut).

Everything works with the keyboard **or the mouse**: click, double-click, right-click to go up, wheel (`Shift`+wheel scrolls a cut name). `?` opens the help, `,` the settings, `c` the trash, `q` quits, `Ctrl+Z` suspends (`fg` to return). The layout adapts from 80×24 to large screens.

## First scan and Explorer

`r` starts the scan: every local partition, **read-only**, from a few seconds to a few tens of seconds. The result is kept in an index: later starts are instant. `Esc` cancels a running scan (the previous index stays).

![Explorer](guide/captures/en/02-explorateur.svg)

The **Explorer** lists folders from largest to smallest, with their bar and risk; the strip at the bottom shows them as blocks (`t` shows or hides it).

| Key | Action |
|---|---|
| `Enter`, `→`, double-click | open the folder |
| `Backspace`, `←`, right-click | go up (or click the breadcrumb) |
| `s` | sort: size, name, number of files, recent |
| `d` | detailed mode (number of files, last modified) or simple (bar) |
| `g` | breakdown by type (videos, archives, disk images…) of the selected folder |
| `R` | rescan only this folder |
| `e` | exclude this folder from future scans (or include it again) |
| `o` / `O` | open with the default application / show in the file manager |
| `Space` | add to the basket |

An unreadable folder is marked ⚠ (and counted apart); `sudo jdd scan --privileged` can measure it, without offering to clean anything outside your account.

## Treemap

![Treemap](guide/captures/en/03-treemap.svg)

Each block's area is its size. Click or `Enter` to go in, right-click to go up, arrows to move from block to block. `m` changes the colour: **by risk**, **by content** (videos, code, caches…) or **by age**. `d` (detailed mode) adds the percentage and the sub-folders inside each block.

## Large files

![Large files](guide/captures/en/04-gros-fichiers.svg)

Every file on the disk, largest first, with its age, type and folder. Filters: `t` type, `f` minimum size, `a` age (or click `[ ]`), `s` order (size, age, name). The card says what the type is ("disk image: often downloadable again") and when the file was last opened. Files already in the trash are not listed.

## Caches

![Caches](guide/captures/en/05-caches.svg)

Known caches, grouped by family (Dev, Desktop, Browsers, System, Editors, Android…), with what you lose and how to get it back. `Space` puts every folder of a cache in the basket. When the tool has its own cleanup command (`npm cache clean`, `flatpak uninstall --unused`…), `x` runs it after confirmation, and `C` copies it to the clipboard. Caches of applications that are no longer installed are found in the [Applications](#applications) tab, "Leftovers" sub-tab.

## Dev

![Dev](guide/captures/en/06-dev.svg)

Three sub-tabs (`Tab`):

- **Installed tools**: versions installed by nvm, fnm, volta, pyenv, conda, rustup, SDKMAN, asdf, mise, the Android SDK…, and their size.
- **Projects**: every project found, its activity, its **git** state and the space taken by its **regenerable** folders (`target`, `node_modules`, `.venv`, `build`…). `→` expands a project. A repository with **uncommitted or unpushed** work is marked ⚠: only its git-ignored folders can go to the basket, the code stays.
- **Unused**: versions of a tool that no project can use (never the default version nor the system one); `x` runs the official command (`nvm uninstall`…).

`s` sorts by largest regenerable or inactive projects (6 months or more) first. After cleanup, the card says how to rebuild everything (`cargo build`, `npm install`…).

## Docker

![Docker](guide/captures/en/07-docker.svg)

Images, containers, volumes and build cache, read **through the engine's commands** (`docker` or `podman`), never from `/var/lib/docker`. The most recent images of each repository are kept (★, `g` keeps 1, 2, 3 or 5); the others are suggested. `Space` selects, `x` cleans up through the engine's commands after confirmation (two confirmations for volumes). `j` sets how long the build cache is kept; `m` switches between Docker and Podman when both are installed; a remote engine (`DOCKER_HOST`) is flagged as such.

## Duplicates

`Enter` starts the search for duplicate files (size, then fingerprint, then byte-by-byte comparison). **Identical** and **nearly identical folders** are grouped.

![Duplicates](guide/captures/en/08-doublons.svg)

In each group one copy is kept (★), the one in the "tidiest" folder; `Enter` on another copy keeps that one instead. `Space` puts one copy, or the whole group, in the basket; `A` puts every copy of every group. `o` on a group opens all its copies to compare them. Before the trash, each file is compared byte by byte with the ★ copy once more.

- `i`: **similar images** (the same photo resized, recompressed or converted), to check with your own eyes (`o`).
- `f`: **small duplicate files** (16 KB to 1 MB), slower, for this session only.
- On btrfs or XFS, copies that already share their blocks (`cp --reflink`) are recognised: deleting them would free nothing, and `jdd` says so.

## Applications

![Applications](guide/captures/en/09-applis.svg)

Installed applications, **read-only**: packages (apt, dnf, pacman, zypper, apk, Portage, xbps, rpm-ostree, Flatpak, Snap, Nix, Homebrew), games (Steam, Lutris, Heroic, Bottles, itch) and installs **by hand** (AppImage, folders in `~/.local` or `/opt`). `t` shows every package installed on request, not only those in the menu. `→` expands an app into its traces (configuration, cache, data). `x` runs its official uninstall command, after confirmation (with `sudo` in the terminal); its traces are offered next.

![Application leftovers](guide/captures/en/10-applis-restes.svg)

The **Leftovers** sub-tab lists configuration, cache or data folders that no installed application is named after: likely leftovers of uninstalled apps, marked ▲ (software the inventory does not see may still use them).

## Basket, simulation, trash

Everywhere, `Space` adds the line to the basket. `p` opens it:

![Basket](guide/captures/en/11-panier.svg)

`s` **simulates**: the same checks as the real run (permissions, open files, mounts, git repositories), touching nothing.

![Simulation](guide/captures/en/12-simulation.svg)

`Enter` runs it, after a confirmation where "Cancel" is selected by default:

![Confirmation](guide/captures/en/13-confirmation.svg)

![Report](guide/captures/en/14-compte-rendu.svg)

Everything goes to the **desktop trash** (the same as the file manager's, one per partition), and the folders concerned are rescanned. `l` frees the space right away (empties these items from the trash). `c` shows the trash from any tab: `r` restores, `Delete` deletes for good, `v` empties (with confirmation).

![Trash](guide/captures/en/15-corbeille.svg)

The safeguards: never a ■ guarded folder, never outside your account, never across a mount; a file open in a program or an unpushed git repository is flagged first; each item's identity is checked again at the moment of acting.

## Log and History

![Log](guide/captures/en/16-journal.svg)

The **Log** keeps every action (date, item, size, result, command run if any). The **History** sub-tab (`Tab`) follows used space from one scan to the next, partition by partition (`←` `→`); the card compares a scan with the previous one: what grew, what shrank.

![History](guide/captures/en/17-evolution.svg)

## Help and settings

`?` opens the help: every key, tab by tab, and a "Good to know" section.

![Help](guide/captures/en/18-aide.svg)

`,` opens the **settings**, kept between sessions in `~/.config/j-disk-doctor/preferences.toml` (also editable by hand): theme (automatic, dark, light; `NO_COLOR` respected), language (English or French, from the system language by default), scrolling of cut names, Explorer mode and sort, Large files filters, Docker tags kept, disk-full alert threshold, folders excluded from scans.

![Settings](guide/captures/en/19-reglages.svg)

## Commands without the interface

| Command | Purpose |
|---|---|
| `jdd scan` | scan and update the index, without the interface |
| `sudo jdd scan --privileged` | also measure unreadable folders (no cleanup outside your account) |
| `jdd check` | check the free space of each partition; desktop notification when one is almost full (under 10 % **and** under 5 GB, adjustable) |
| `jdd schedule` | schedule `jdd check` every hour and a scan every week (systemd timers of your account, no `sudo`; without systemd: the lines to add to your crontab) |
| `jdd schedule --status` / `--stop` | see / remove what is scheduled |
| `jdd snapshot` … `jdd restore` … | move to another machine (next section) |

Every command has its help: `jdd <command> --help`.

## Moving to another machine: snapshot and restore

`jdd snapshot` keeps what you need to get your working environment back, **without the data**: selected configuration files and the list of what to reinstall (packages, Flatpak and Snap, git repositories, tools, extensions, Docker images). `--list` shows what would be kept, writing nothing:

```text
$ jdd snapshot --list
What the snapshot would save and record to reinstall everything (nothing is copied or written):
Original system: Ubuntu 24.04.5 LTS (ubuntu, x86_64), machine "machine-ana"

Configuration files (4)
  Added package repositories: /etc/apt/sources.list, /etc/apt/sources.list.d/ubuntu.sources (2.8 KB)
  System settings: /etc/environment, /etc/hosts (277 B)

Secrets (1)
  Only saved with jdd snapshot --secrets, encrypted.
  SSH keys: ~/.ssh (46 B)

/etc: 23 other files outside packages, not followed, not kept (a [[sauvegarde]] rule can add some).

To decide (not saved) (3)
  ~/.config/appli-desinstallee  (1.5 MB)
  ~/.serveur-git  (51.9 KB)
  ~/.config/editeur-inventé  (22 B)
  To keep one: a [[sauvegarde]] rule (decision = "garder") in a .toml file in ~/.config/j-disk-doctor/sauvegarde/; see jdd snapshot --help.

Packages installed by hand (97)
  apt (97): apt, base-files, base-passwd, bash, bsdutils, btrfs-progs, coreutils, dash, debconf, debianutils, diffutils, dosfstools, dpkg, e2fsprogs, exfatprogs, findutils, gcc-14-base, git, gpgv, grep, gzip, hostname, init-system-helpers, libacl1, libapt-pkg6.0t64, libassuan0, libattr1, libaudit-common, libaudit1, libblkid1, libbz2-1.0, libc-bin, libc6, libcap-ng0, libcap2, libcom-err2, libcrypt1, libdebconfclient0, libext2fs2t64, libffi8, libgcc-s1, libgcrypt20, libgmp10, libgnutls30t64, libgpg-error0, libhogweed6t64, libidn2-0, liblz4-1, liblzma5, libmd0, libmount1, libncursesw6, libnettle8t64, libnpth0t64, libp11-kit0, libpam-modules, libpam-modules-bin, libpam-runtime, libpam0g, libpcre2-8-0, libproc2-0, libseccomp2, libselinux1, libsemanage-common, libsemanage2, libsepol2, libsmartcols1, libss2, libssl3t64, libstdc++6, libsystemd0, libtasn1-6, libtinfo6, libudev1, libunistring5, libuuid1, libxxhash0, libzstd1, login, logsave, mawk, mount, ncurses-base, ncurses-bin, passwd, perl-base, procps, sed, sensible-utils, sysvinit-utils, tar, tmux, ubuntu-keyring, unminimize, util-linux, xfsprogs, zlib1g

Git repositories (2)
  ~/Projets/site-vitrine  /home/ana/.serveur-git/site-vitrine.git  (master)
  ~/Projets/vieux-prototype  /home/ana/.serveur-git/vieux-prototype.git  (master)

To note (2)
  ~/Projets/analyse-donnees: no remote: a git clone would not bring it back, copy it separately
  ~/Projets/outil-rust: no remote: a git clone would not bring it back, copy it separately
```

```text
$ jdd snapshot
Taking inventory (a few seconds)…
Snapshot written: /home/ana/jdd-snapshot-machine-ana-2026-12-23.tar.gz (3.7 KB), readable by you only.
  4 settings (4 files), 99 items to reinstall.
  1 secret not included: jdd snapshot --secrets adds them, encrypted.
  3 items to decide not included: jdd snapshot --list shows them.

To note (2)
  ~/Projets/analyse-donnees: no remote: a git clone would not bring it back, copy it separately
  ~/Projets/outil-rust: no remote: a git clone would not bring it back, copy it separately
```

The archive is readable by you only and opens without jdd (`tar xzf`), with instructions inside. Secrets (SSH keys, tokens, keyrings) go in only with `--secrets`, encrypted with a passphrase (`age` format). On the new machine, `jdd restore` shows the plan, then asks before each step; nothing is overwritten (a different file already there first goes to jdd's own trash), and you can resume where you stopped:

```text
$ jdd restore jdd-snapshot-machine-ana-2026-12-23.tar.gz --plan
Restoring the snapshot of "machine-ana" (Ubuntu 24.04.5 LTS (x86_64), 2026-12-23)
on this machine: Ubuntu 24.04.5 LTS (x86_64), Debian/Ubuntu family

1. Files of /etc, set aside (nothing is written into /etc)
   configs/etc/ → ~/etc-de-machine-ana/ (4)

2. Git repositories (a folder already there is left alone)
   git clone --branch master /home/ana/.serveur-git/site-vitrine.git ~/Projets/site-vitrine
   git clone --branch master /home/ana/.serveur-git/vieux-prototype.git ~/Projets/vieux-prototype

To do by hand
  /etc of the old machine, compare then carry over with sudo: diff -ru ~/etc-de-machine-ana /etc

Nothing was run. To restore step by step:
  jdd restore /home/ana/jdd-snapshot-machine-ana-2026-12-23.tar.gz
Or as a script, to read first:
  jdd restore /home/ana/jdd-snapshot-machine-ana-2026-12-23.tar.gz --script restore.sh
```

`--script restore.sh` writes the same plan as an `sh` script, to read first, for a machine without jdd. Files from `/etc` are put aside (`~/etc-de-<machine>/`), never written into `/etc`. Detailed design (in French): [SNAPSHOT.md](SNAPSHOT.md).

## Rules, safety, privacy

- What `jdd` recognises (caches, build folders, guarded folders, what the snapshot keeps) comes from **rules** in TOML, built in or added by you in `~/.config/j-disk-doctor/`: format in [REGLES.md](REGLES.md) (in French).
- `jdd` never connects to the network, sends nothing, never updates itself.
- Principles and safeguards: [SCOPE.md](SCOPE.md) (in French); report a vulnerability: [SECURITY.md](../SECURITY.md).
- `jdd`'s files: the index and log in `~/.local/share/j-disk-doctor/`, settings and rules in `~/.config/j-disk-doctor/` (they follow `XDG_DATA_HOME` and `XDG_CONFIG_HOME`).
