<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/logo-on-dark.svg">
    <img src="assets/logo/logo-on-light.svg" alt="Railshot" width="440">
  </picture>
</h1>

A game engine in Rust for all kinds of games, with its own renderer and visual editor. It runs on Windows.
**Very high frame rates come first.** AI tools can work in the editor too, over [MCP](https://modelcontextprotocol.io).

![The first room](docs/first-room.png)

> **Where it is today:** the very first version, with one example room, a first-person player and a basic editor.
> Other cameras and players, game scripting and bigger worlds are still to come. The goal is a full engine that can
> stand next to the big ones, and [the plan](PLAN.md) shows the way there.

## What it does

- **Fast renderer.** Materials are baked once at the start, shadows are redrawn only when something moves,
  and copies of a shape share one draw call. The first room runs at about 1,600 FPS at 2560x1440 on an
  RTX 5070 Ti and a Ryzen 9950X3D, with the slowest 1% of frames at about 650 FPS.
- **Editor in the same program.** Press F1 while playing. Select, move, turn, duplicate, undo and save.
- **Physics and first-person movement** at a fixed 120 steps a second, with mouse input read every frame.
- **Works with AI tools.** 20 MCP tools to inspect and change scenes, play, walk through a level,
  take screenshots and measure speed.
- **Model import** from Claude's 3D Builds exports (with parts, colours and real sizes) and STL files.
- **Built-in benchmark** that flies a fixed route and saves a report.

![The editor](docs/editor.png)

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

`railshot.exe --help` lists all options, and `railshot.exe --fullscreen --bench 8` measures your computer.

## Use it with an AI tool

The project has an `.mcp.json`, so [Claude Code](https://claude.com/claude-code) finds the server when you
open this folder. Approve the `railshot` server, then ask for something like "add two pillars by the door and
show me". For other MCP programs, use `target\release\railshot-mcp.exe` as a stdio server.

AI tools never get in your way: the engine they start has no window and no sound, only an icon in the system
tray. Click it to watch or join in. Close the window and the engine goes back to the tray.

The server only talks to the engine on your own computer, with a new secret key each time the engine starts.

## Where things are

`crates/engine` is the engine and editor, `crates/mcp` is the MCP server, and `scenes` has the levels.
[PLAN.md](PLAN.md) has the design choices and what comes next.
[CONTRIBUTING.md](CONTRIBUTING.md) explains how to help.

## Built on

[wgpu](https://wgpu.rs), [winit](https://github.com/rust-windowing/winit), [Rapier](https://rapier.rs),
[Kira](https://github.com/tesselode/kira), [egui](https://github.com/emilk/egui) and the
[Rust MCP library](https://github.com/modelcontextprotocol/rust-sdk).

## License

Under either the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as you prefer.
Unless you say otherwise, anything you contribute is licensed the same way, without extra terms.
