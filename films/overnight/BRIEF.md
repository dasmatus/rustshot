# Brief: Overnight

A film about the idea behind LosOS, and the operating system its author built and
deleted first. 1920x1080, 60 fps, 37.5 s, 120 BPM, no voice-over.

**Viewer:** a developer or self-hoster who has not heard of either system.

**Believe afterwards:** a system that is thrown away every night cannot rot.

## What each line rests on

| On screen | Fact |
|---|---|
| I built my own OS. | MatuushOS, from the author's published posts. It had five home-made tools: mtinit, pm, Imager, Recenv and Mii. |
| One broke. All stopped. | The posts say each broken link stopped the rest. The film picks `pm` as the first. That choice is illustrative. |
| So I deleted it. | The project was deleted in January 2026. |
| LosOS deletes itself every night. | The root filesystem is a tmpfs, and the box reboots nightly at 00:07. "Itself" means that root filesystem. Listed paths live on an encrypted disk and stay. |
| A home server gets messy. | Anything written outside the kept paths is gone after the reboot. The stray file names are illustrative. |
| Your files stay. | `/home/notshared`, `/home/shared`, `/var` and `/etc/keys` are all kept paths. |
| Every morning, brand new. | The reboot starts from the same built system each time. |

LosOS is a separate project on a different base. The film never says it contains or
continues MatuushOS code: the first name is erased in full before the second is typed.

## Not claimed

Backups, a finished 1.0, a signed system, or that a reboot always removes an intruder.

## Exceptions to the house rules

- The 31 words counted by `--check` are the headlines and the name. Labels on tiles,
  such as tool names and file names, are props and are not counted.
- The teal, coral and near-black palette and the salmon are LosOS's own.
- Four kept paths are shown; the system keeps more.
