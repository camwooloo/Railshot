<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/logo-on-dark.svg">
    <img src="assets/logo/logo-on-light.svg" alt="Railshot" width="440">
  </picture>
</h1>

A game engine in Rust for all kinds of games, with its own renderer and visual editor. It runs on Windows.
**Very high frame rates come first.** AI tools can work in the editor too, over [MCP](https://modelcontextprotocol.io).

![The old town at golden hour, in third person](docs/games/third-person.jpg)

> **Where it is today:** an early version. You can build scenes, choose a look and a kind of player, import models, and
> script small games. Character animation, bigger worlds and much more are still to come. The goal is a full engine that
> can stand next to the big ones, and [the plan](PLAN.md) shows the way there.

Every picture on this page is a real capture from the engine.

## For every kind of game

A scene chooses its own player and camera, or none at all when a script does everything.

| First person | Third person |
| :-: | :-: |
| <img src="docs/games/first-person.jpg" alt="A dark hall in first person"> | <img src="docs/games/third-person.jpg" alt="An explorer in an old town, seen from behind"> |
| `--scene first-room` | `--scene old-town` |
| **Top-down** | **Side view** |
| <img src="docs/games/top-down.jpg" alt="A kitchen garden seen from above"> | <img src="docs/games/side-view.jpg" alt="Grassy steps with coins, seen from the side"> |
| `--scene top-down`: pick the pumpkins | `--scene side-view`: collect the coins |

## In every graphics style

The same town, the same models, 16 ready-made styles. Pick one in the editor or ask your AI tool for the look you want
in your own words, then change any of its settings and save it as your own. Only the direction of the sun was set for
these pictures.

| `realistic-day` | `golden-hour` | `overcast` | `moonlit-night` |
| :-: | :-: | :-: | :-: |
| <img src="docs/styles/realistic-day.jpg" alt="The old town in the realistic-day style"> | <img src="docs/styles/golden-hour.jpg" alt="The old town in the golden-hour style"> | <img src="docs/styles/overcast.jpg" alt="The old town in the overcast style"> | <img src="docs/styles/moonlit-night.jpg" alt="The old town in the moonlit-night style"> |
| Lifelike clear daylight | Low evening sun and long shadows | Soft grey daylight | Blue moonlight, stars and lamps |
| **`rainy-neon`** | **`winter`** | **`space`** | **`dark-hall`** |
| <img src="docs/styles/rainy-neon.jpg" alt="The old town in the rainy-neon style"> | <img src="docs/styles/winter.jpg" alt="The old town in the winter style"> | <img src="docs/styles/space.jpg" alt="The old town in the space style"> | <img src="docs/styles/dark-hall.jpg" alt="The old town in the dark-hall style"> |
| Wet city night with mirrors in every puddle | Falling snow that lies on everything | Hard sun, black sky, no air | Dark, misty and lit by lamps |
| **`cartoon`** | **`comic-ink`** | **`hand-painted`** | **`low-poly`** |
| <img src="docs/styles/cartoon.jpg" alt="The old town in the cartoon style"> | <img src="docs/styles/comic-ink.jpg" alt="The old town in the comic-ink style"> | <img src="docs/styles/hand-painted.jpg" alt="The old town in the hand-painted style"> | <img src="docs/styles/low-poly.jpg" alt="The old town in the low-poly style"> |
| Clean colours, two steps of light, outlines | Black ink on paper | Soft brush strokes | Flat facets and plain colours |
| **`retro-pixel`** | **`noir`** | **`horror`** | **`dreamy-pastel`** |
| <img src="docs/styles/retro-pixel.jpg" alt="The old town in the retro-pixel style"> | <img src="docs/styles/noir.jpg" alt="The old town in the noir style"> | <img src="docs/styles/horror.jpg" alt="The old town in the horror style"> | <img src="docs/styles/dreamy-pastel.jpg" alt="The old town in the dreamy-pastel style"> |
| Big pixels and few colours | Black and white film | Sickly, dark and foggy | Pale, glowing and soft |

## What it does

- **Lifelike light.** Sun and sky, bounced light, soft shadows, reflections, light shafts, fog, rain and snow, and
  materials with real roughness and metal. Or none of that: the drawn styles use the same renderer.
- **Faster on any graphics card.** Upscaling draws at a smaller size and scales up sharply. NVIDIA Reflex lowers input delay.
- **Ray tracing as an option**, for exact shadows and reflections on cards that can do it.
- **Discord.** Show what a player is doing and how big their group is, with invites and join requests, from a few lines of script.
- **Four quality levels** for slow and fast computers. See [how fast it is](#how-fast-it-is).
- **Models from almost anywhere.** GLB, glTF, FBX, OBJ and STL, with their pictures and materials, so models from
  [Fab](https://www.fab.com) and similar sites work when they come in one of those formats. Drop a file on the editor, use
  Add > Import, or ask your AI tool. Material picture sets work too. Animations are not imported yet.
- **Game scripts** in [Luau](https://luau.org), a small and fast language. They reload while you play.
- **Editor in the same program.** Press F1 while playing. Select, move, turn, duplicate, undo and save.
- **Physics** at a fixed 120 steps a second, with mouse input read every frame.
- **Works with AI tools.** They can build scenes, choose styles, write and test scripts, play, take
  screenshots and measure speed over MCP.
- **Models from Claude.** [3D Builds](https://claude.ai) exports come in with their parts, colours and real sizes.

![The editor](docs/editor.jpg)

## How fast it is

Average FPS, with the average of the slowest 1% of frames in brackets, at 2560x1440 on an RTX 5070 Ti and a
Ryzen 9950X3D. Drawn without a window, best of three runs, because other programs were open.

| Quality | First room | Old town (1,340 objects, 670,000 triangles) |
| --- | --- | --- |
| Low | 1,619 (584) | 889 (346) |
| Medium | 1,244 (574) | 772 (316) |
| High, the default | 844 (467) | 555 (262) |
| Ultra | 589 (342) | 503 (256) |

At high quality, with the options in the editor's Performance panel (average of two runs):

| | First room | Old town |
| --- | --- | --- |
| High | 820 | 560 |
| Upscaling: quality | 1,139 | 793 |
| Upscaling: balanced | 1,326 | 865 |
| Upscaling: performance | 1,432 | 981 |
| Ray tracing | 705 | 400 |
| Ray tracing, upscaling: quality | 1,069 | 677 |

In the old town with upscaling, the driver measured 1.9 to 2.1 ms from input to finished picture with Reflex, and 3.9 to 4.6 ms without.

| Reflections without ray tracing | With ray tracing |
| :-: | :-: |
| <img src="docs/rays-off.jpg" alt="A wet town square at night. Reflected lamps are too bright and in the wrong place"> | <img src="docs/rays-on.jpg" alt="The same square with ray tracing. Lamps are mirrored in the right place"> |

`railshot.exe --fullscreen --bench 8 --quality low` measures your own computer.

## Get started

You need Windows 10 or 11, a graphics card with Vulkan or DirectX 12, and [Rust](https://rustup.rs).

```powershell
git clone https://github.com/camwooloo/Railshot
cd Railshot
cargo build --release
.\target\release\railshot.exe
```

| Key | What it does |
| --- | --- |
| Click, Esc | Catch and free the mouse |
| WASD, Shift, Space | Walk, run, jump |
| F1 | Switch between playing and the editor |
| F11 | Full screen |
| Ctrl+S | Save the scene in the editor |

`railshot.exe --scene old-town` opens another example, and `railshot.exe --help` lists all options.

## Use it with an AI tool

The project has an `.mcp.json`, so [Claude Code](https://claude.com/claude-code) finds the server when you
open this folder. Approve the `railshot` server, then ask for something like "make this look like a cosy
autumn evening, and show me". For other MCP programs, use `target\release\railshot-mcp.exe` as a stdio server.

AI tools never get in your way: the engine they start has no window and no sound, only an icon in the system
tray. Click it to watch or join in. Close the window and the engine goes back to the tray.

The server only talks to the engine on your own computer, with a new secret key each time the engine starts.

## Discord in your game

1. Make an application at [discord.com/developers](https://discord.com/developers/applications) and copy its application id.
2. Put it in the editor under Discord, or ask your AI tool to do it. Friends now see what you play while the window is open.
3. For more, say it in a script:

```lua
discord.show{details = "Level 3", state = "Looking for a way out"}
discord.party{id = "room-7", size = 2, max = 4, code = "secret"}   -- lets others join
on("discord_join", function(code) print("bring this player to " .. code) end)
```

An invite hands your code to the other player's game. Connecting the players is up to the game, because the engine has no
multiplayer of its own yet.

## Where things are

`crates/engine` is the engine and editor, and `crates/mcp` is the MCP server. `scenes`, `scripts`, `models` and
`materials` hold the examples, and your own.
[PLAN.md](PLAN.md) has the design choices and what comes next.
[CONTRIBUTING.md](CONTRIBUTING.md) explains how to help.

## Built on

[wgpu](https://wgpu.rs), [winit](https://github.com/rust-windowing/winit), [Rapier](https://rapier.rs),
[Kira](https://github.com/tesselode/kira), [egui](https://github.com/emilk/egui), [Luau](https://luau.org) through
[mlua](https://github.com/mlua-rs/mlua), [ufbx](https://github.com/ufbx/ufbx), [gltf](https://github.com/gltf-rs/gltf) and the
[Rust MCP library](https://github.com/modelcontextprotocol/rust-sdk).

## License

Under either the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as you prefer.
Unless you say otherwise, anything you contribute is licensed the same way, without extra terms.
