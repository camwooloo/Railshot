# Railshot plan

A game engine in Rust for all kinds of games, on Windows first. The long-term goal is an engine that can
compete with the big ones, such as Unreal Engine.
Very high FPS comes first. When a feature and frame rate conflict, frame rate wins
or the feature gets a cheaper form.

## For every kind of game

- The core (renderer, physics, scenes, sound, editor, MCP) knows nothing about any one kind of game.
- What belongs to a kind of game, such as a player and its camera, is a part that a scene chooses or leaves out:
  first person, third person, top-down, side view or none. Game rules are scripts.
- There is a starter game for each. A fast shooter is the first big test, because it asks the most of
  frame rate and input.

## Choices

| Part | Choice | Why |
| --- | --- | --- |
| Graphics access | `wgpu` (Vulkan or DirectX 12) | Talks to the driver for us. Everything drawn is our own renderer and shaders. |
| Window and input | `winit` | Standard, raw mouse input |
| Physics | `rapier3d` | Fast, has a character controller |
| Sound | `kira` | Made for games |
| Scripts | Luau through `mlua` | Small, fast, easy for people and AI tools, and closed off from files and the network |
| Model files | `gltf` and `ufbx` | GLB, glTF, FBX and OBJ, the formats that model sites offer |
| Editor widgets | `egui` | Buttons and text only. Selection, gizmo, undo and scene tools are ours. |
| AI access | `rmcp`, the official Rust MCP library | Runs in a separate small program, so it costs the game nothing |

## How it stays fast

- Work is done once and reused: materials are baked to textures at startup, and shadows
  are redrawn only when something moves.
- Objects that share a shape are drawn together in one call.
- Physics runs at a fixed 120 steps per second. Looking around uses the newest mouse input every frame.
- Things out of view are skipped, for the picture and for each shadow. Moving something only redraws the shadows it touches.
- The FPS counter is rebuilt a few times a second, not every frame.
- Every change to the renderer is checked with the built-in benchmark, in a release build.

## The look

The engine has no look of its own. One table of settings in `look.rs` describes the light, sky, weather, shading and
picture, each with a plain description that people and AI tools can read. A graphics style is a saved set of them.
Seventeen are built in, and a project can save its own.

Bounced light comes from a grid of probes, renewed a few at a time after something changes. Costly effects belong to
the higher quality levels, and an effect that a scene doesn't use costs nothing.

## Working with Claude

Claude is the link between its artifacts and the engine: it reads the artifact, then drives the
engine over MCP. The engine never needs to sign in to claude.ai.

| Artifact | What it gives the engine | When |
| --- | --- | --- |
| 3D Builds | Models with their parts, colours, materials and real sizes, from Claude's full export. STL files also work, without colours. | First version |
| Design System | Element colours for glow, embers and light, read from the style guide | First version |
| Data | A performance dashboard, made from the benchmark reports the engine saves | Reports in the first version |
| Sheets, Whiteboard, Docs | Level layouts and item lists that Claude turns into scenes with one batch command | First version, through Claude |
| Design | Menus and on-screen displays, rebuilt by Claude with `write_menu` | Through Claude |

3D Builds does not make weapons, not even as props or replicas. Weapon models for the game
need their own path: built in the engine, or imported from other modelling tools.

AI tools use the engine without a window or sound. Only a person can open it, from the system tray.

Several tests run at once, each in a program of its own, so that a crash or a slow script stops only one. They share the PC through
small files in `.railshot` in the person's own folder: a list of all engines, and locks for drawing, for measuring speed and for free places.
One more small program shows the tray icon and its window for all of them.

## Steps

Done:

1. **First version:** one lit room to walk in, FPS counter, editor with select and move,
   3D Builds import, MCP connection, benchmark.
2. **Any kind of game, in any style:** players and cameras to choose from, scripts, a renderer for indoors and outdoors,
   graphics styles, quality levels, and import of textured models and materials.
3. **Graphics card features:** upscaling that works on every card, ray traced shadows and reflections as an option, and lower
   input delay with Reflex. Ray tracing and Reflex need Vulkan and turn themselves off where a card can't do them.
4. **Discord:** what a player is doing, party size, join requests and invites, with a few settings or script calls.
5. **Good from the start:** more detail in every style, built-in sounds, movement that feels good without tuning, a walking
   character, building blocks, ready-made scripts and starter games, so that a short request to an AI tool gives a good game quickly.
6. **DLSS**, as an optional part. NVIDIA's own files can't be in this repository, so it is added on your own computer.
   It stays cleaner in motion than our own upscaling, but costs more time than it saves in scenes as light as these.
7. **First showcase:** a landing bay whose parts all come from 3D Builds, with glowing parts and worn edges in imported designs.
8. **Imported characters that move:** skeletons and animations from GLB and FBX files, bent on the graphics card, that fit
   themselves to how a character is moved.
9. **Detailed anime:** characters with drawn faces and hair but real cloth, leather and metal, hair and clothes that swing,
   painted trees, grass and ferns, and the starter game `shrine-hill`.
   For dark fantasy there are the style `dark-anime`, the blocks of the theme `ruins` and the starter game `ember-ruins`, and the style `crimson-hall`
   with the blocks of the theme `dark-hall` and the scene `crimson-hall`.
   Characters are made from settings, in 3D and in 2D from the same file.

   Still to do for the look, a dark fantasy anime with the detail of a painting:
   - **Faces:** more variety in shape, eyes and age, finer shading around the eyes, nose and mouth, and faces that move while talking.
   - **Costumes:** more pieces with bold shapes, such as layered skirts and gauntlets, more kinds of crowns and masks, and more than one cut of coat.
   - **Cloth:** painted folds on coats and skirts as on the cape, holes with light behind them.
   - **Hair:** more styles, loose strands that catch the light, and less of a helmet shape on top.
   - **Hands and poses:** relaxed fingers, more poses, and movements for fights and spells.
   - **Light and air:** a soft glow over the whole picture, coloured mist, and particles with shapes such as butterflies and petals.
   - **Scenery:** more kinds of ruins, statues and stairs, and plants at the foot of walls.
   - **Speed:** measure `ember-ruins` at high on a computer that does nothing else. A figure has up to 150,000 triangles and needs simpler versions for far away.

   **Animation tools:** feet that fit the ground, bodies that fall by physics, and cutscenes with a page of their own and the scene `uninvited`.

10. **Games as their own programs:** play any scene with one press on every page, and export a project as a program with its
    own name and icon, as one file or as a folder for Steam. AI tools can do all of it.

Next:

11. **Big scenes:** skipping what is hidden behind other things, simpler models far away and cutting up large models are done,
    and so are open worlds: land to sculpt, paint and plant on a page of its own, and only what is near the player awake.
    Compressed pictures, loading models while playing, water, and land in ray tracing come next.
12. **Living worlds:** moving parts from 3D Builds joints. Visual effects and their page are done. Menus, displays and animated badges have a format, a designer and AI tools of their own. Enemies that find their way, hide and fight are done.
13. **Saved games, changeable keys and gamepads** are done, also for AI tools.
14. **Full examples:** a fast first-person shooter, then a small game of another kind.
