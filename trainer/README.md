# GTA 6 Trainer

For one exact game: PPSA01547, version 01.003.001, on a PS5 that runs homebrew. Written for system software 14.42. On any other version of the game it does nothing. How to use it is in the [main README](../README.md#gta-6-trainer).

It changes data only. The game's program code, which 14.00 to 14.42 lock, is never read or written. With every switch off it only reads. It turns everything off when the game starts again, when the console was asleep, or when 40 changes in a row are refused. Its page is on port 6172 and answers only the home network.

| File | What it is |
|---|---|
| `src/core.c` | The trainer. `extra.h` holds stamina, cars, money, time and relationship; `more.h` holds weapons, police, random car and places; `motion.h` holds running, jumping, and people and cars that fly; `cars.h` holds car names |
| `src/plat_ps5.c`, `src/ptwalk.c` | The PS5 side |
| `src/main.c`, `src/page.html`, `src/bg.webp` | The page. Without `bg.webp` it gets a plain background |
| `test/run.sh` | Tests against a pretend game. Needs only gcc and python3 |
| `test/web.sh` | The whole program with the pretend game, on port 6172 of your PC |
| `test/trace.h` | For a try next to a loaded trainer: build with `-DPORT=6174 -include test/trace.h` and it writes down what `motion.h` does |
| `test/dry.c` | The real program on the real game, but every change only goes to a file |
| `build.sh` | Makes `gta6-trainer.elf` |

A game update needs new addresses. They are at the top of `src/core.c`, `src/extra.h` and `src/more.h`.

License: GPL-3.0. The people whose work it uses are in [THIRD-PARTY.md](../THIRD-PARTY.md).
