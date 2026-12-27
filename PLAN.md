# Railshot plan

A game engine in Rust for all kinds of games, on Windows first. The long-term goal is an engine that can
compete with the big ones, such as Unreal Engine.
Very high FPS comes first. When a feature and frame rate conflict, frame rate wins
or the feature gets a cheaper form.

## For every kind of game

- The core (renderer, physics, scenes, sound, editor, MCP) knows nothing about any one kind of game.
- What belongs to a kind of game, such as a first-person player, is a part that a project can swap or leave out.
  Today the first-person player is still built in. Step 3 moves it out.
- The first-person room is the first example. A fast shooter is the first real test, because it asks the most of
  frame rate and input. Later examples cover other kinds.

## Choices

| Part | Choice | Why |
| --- | --- | --- |
| Graphics access | `wgpu` (Vulkan or DirectX 12) | Talks to the driver for us. Everything drawn is our own renderer and shaders. |
| Window and input | `winit` | Standard, raw mouse input |
| Physics | `rapier3d` | Fast, has a character controller |
| Sound | `kira` | Made for games |
| Editor widgets | `egui` | Buttons and text only. Selection, gizmo, undo and scene tools are ours. |
| AI access | `rmcp`, the official Rust MCP library | Runs in a separate small program, so it costs the game nothing |

## How it stays fast

- Work is done once and reused: materials are baked to textures at startup, and shadows
  are redrawn only when something moves.
- Objects that share a shape are drawn together in one call.
- Physics runs at a fixed 120 steps per second. Looking around uses the newest mouse input every frame.
- The FPS counter is rebuilt a few times a second, not every frame.
- Every change to the renderer is checked with the built-in benchmark, in a release build.

## The look

Real materials in a dark stone room, a nearly white main lamp,
one element that owns the glow, things drifting in the air, no perfect mirrors.

## Working with Claude

Claude is the link between its artifacts and the engine: it reads the artifact, then drives the
engine over MCP. The engine never needs to sign in to claude.ai.

| Artifact | What it gives the engine | When |
| --- | --- | --- |
| 3D Builds | Models with their parts, colours, materials and real sizes, from Claude's full export. STL files also work, without colours. | First version |
| Design System | Element colours for glow, embers and light, read from the style guide | First version |
| Data | A performance dashboard, made from the benchmark reports the engine saves | Reports in the first version |
| Sheets, Whiteboard, Docs | Level layouts and item lists that Claude turns into scenes with one batch command | First version, through Claude |
| Design | Menus and on-screen displays, brought in from the canvas | Step 3 |

3D Builds does not make weapons, not even as props or replicas. Weapon models for the game
need their own path: built in the engine, or imported from other modelling tools.

AI tools use the engine without a window or sound. Only a person can open it, from the system tray.

## Steps

1. **First version:** one lit room to walk in, FPS counter, editor with select and move,
   3D Builds import, MCP connection, benchmark.
2. **Richer content:** glTF import with textures, moving parts from 3D Builds joints such as doors,
   more lights, baked light for soft bounce.
3. **Any kind of game:** game logic apart from the engine, with scripting, and cameras and players to choose from:
   first person, third person, top-down and side view. Menus from Design.
4. **Living worlds:** character animation, simple AI, effects.
5. **First full example:** a fast first-person shooter, then a small game of another kind.
6. **Big levels:** loading in pieces, hiding what can't be seen, upscaling (DLSS).
