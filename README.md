<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/logo-on-dark.svg">
    <img src="assets/logo/logo-on-light.svg" alt="Railshot" width="440">
  </picture>
</h1>

A game engine in Rust for all kinds of games, with its own renderer and visual editor. It runs on Windows.
**Very high frame rates come first.** AI tools can work in the editor too, over [MCP](https://modelcontextprotocol.io).

**[Download Railshot for Windows](https://github.com/camwooloo/Railshot/releases/latest)**

![An anime wanderer with silver hair, a red scarf and thorned armour in a field of red grass, below dark cliffs and glowing vents](docs/anime/red-moor.jpg)

## Everything built in

- 🎭 **A character creator**. Pick the face, eyes, hair and outfit, or describe them to your AI tool, and Railshot makes
  a detailed anime character itself, in 3D or drawn in 2D, with bones, animations, and hair and cloth that move. No models from anywhere else needed.
- ⚔️ **Characters ready to fight**. They strike, smash, dodge, get hurt and fall, and cast spells with light, sparks and sound.
  For spells, one ready-made script is all it takes. [See them move](#characters-that-move-fight-and-cast-spells).
- 🎹 **A music and sound studio**. Instruments, a pattern editor and a mixer for soundtracks and sound effects, right inside
  the engine. You can play it yourself, and so can your AI tool.
- 🖼️ **Menus and displays**. Title screens, settings, health bars, inventories and shops, designed on a page of their own.
  [See the designer](#menus-and-displays).
- 🎮 **Saved games, gamepads and changeable keys**. Every game can save and go on later, and plays with a gamepad from the start.
  [See the page for it](#saved-games-keys-and-gamepads).
- 🧪 **Many AI tests at once, out of your way**. AI tools try out several things at the same time in the background, while you
  keep using your PC. All you see is one tray icon, and a click on it shows what is happening, live.
  [How it works](#many-tests-at-once).

| Characters in 3D | The same maker in 2D |
| :-: | :-: |
| <img src="docs/anime/heroine.jpg" alt="An anime wanderer with white hair, thorned shoulder armour and a red cape in front of a ruined castle"> | <img src="docs/anime/characters.jpg" alt="Four drawn characters side by side: a knight in dark armour, a pale warden, a scout in green and a mage in blue"> |
| **Music and sound studio** | **Many AI tests at once** |
| <img src="docs/studio.jpg" alt="The studio with fifteen instruments, their clips, the notes of a piano and the settings of its sound"> | <img src="docs/tests.jpg" alt="A window with live pictures of five running tests"> |

> **Where it is today:** an early version. You can start from a ready-made game, build scenes, choose a look and a kind of
> player, import models, and script small games. Bigger worlds, multiplayer and much more are
> still to come. The goal is a full engine that can stand next to the big ones, and [the plan](PLAN.md) shows the way there.

Every picture on this page is a real capture from the engine.

## Characters that move, fight and cast spells

Every 3D character that Railshot makes comes with these movements. Hair, scarves, capes and torn cloth
swing along by themselves.

<img src="docs/moves/spell.gif" width="100%" alt="A wanderer gathers light in both hands while shards of light circle on the ground, and sends a glowing ball into a black rock, where it bursts">

| Strike, smash and dodge | Running |
| :-: | :-: |
| <img src="docs/moves/fight.gif" alt="The wanderer strikes, brings both fists down and leaps back"> | <img src="docs/moves/run.gif" alt="The wanderer runs through red grass, with hair and cape flying behind"> |

For the spell, give a character the ready-made script `spell`. The key Q casts it when you play as that character, and colour, speed and range are settings.
The other movements are one line in a script:

```lua
self:animate("Strike")                  -- or Smash, Dodge, Hurt, Cast, Wave
self:animate("Defeat", {hold = true})   -- stays down
self.face = "angry"
```

Walk around in the picture at the top with `--scene red-moor`. Its grass grows by itself on the ground, made on the graphics card,
and its cliffs are worn by simulated rain.

## Start from a game that already plays

Eleven small games come with the engine, each with its own goal, creatures, sounds and people to talk to. Start one, change
whatever you like, and it is yours. In the editor they are under Scene > New from a starter game, and AI tools can start
them in one step.

| Third person | First person | Side view |
| :-: | :-: | :-: |
| <img src="docs/games/village-quest.jpg" alt="An explorer on a village square"> | <img src="docs/games/neon-city.jpg" alt="A wet city street at night with neon signs"> | <img src="docs/games/side-platformer.jpg" alt="Floating grassy ground with coins and bricks, seen from the side"> |
| `--game village-quest` | `--game neon-city` | `--game side-platformer` |
| **Top-down** | **Third person, climbing** | **First person, underground** |
| <img src="docs/games/top-down-forest.jpg" alt="A forest clearing with a campfire, seen from above"> | <img src="docs/games/sky-islands.jpg" alt="Islands floating above the clouds"> | <img src="docs/games/dungeon-escape.jpg" alt="A torchlit hall with columns and a gate"> |
| `--game top-down-forest` | `--game sky-islands` | `--game dungeon-escape` |
| **Low gravity** | **Third person, anime** | |
| <img src="docs/games/moon-base.jpg" alt="Domes and a glowing reactor on a moon"> | <img src="docs/games/shrine-hill.jpg" alt="An anime heroine below a red gate and cherry trees"> | <img src="docs/games/ember-ruins.jpg" alt="An anime wanderer in a red cape on the road to a ruined castle"> |
| `--game moon-base` | `--game shrine-hill` | `--game ember-ruins` |
| **Open world** | **Fights** | **Fast movement** |
| <img src="docs/games/wild-valley.jpg" alt="A ruined tower in a green valley with autumn trees and mountains all around"> | <img src="docs/games/raider-keep.jpg" alt="Raiders surround an anime wanderer in the court of an old keep"> | <img src="docs/games/rooftop-run.jpg" alt="An anime runner on a roof high above a city, with lit signs ahead"> |
| `--game wild-valley` | `--game raider-keep` | `--game rooftop-run` |
| **Lanes and champions** | **First person, weapons** | |
| <img src="docs/games/gaslight-lanes.jpg" alt="A lane between brick houses at dusk, with an iron railway above"> | <img src="docs/games/target-town.jpg" alt="A rifle held in first person in a sunny training town with targets"> | <img src="docs/games/rune-vale.jpg" alt="Champions and troops in blue and red fight at a river, seen from above"> |
| `--game gaslight-lanes` | `--game target-town` | `--game rune-vale` |

`--game blank` is a meadow and a player for a game of your own. A scene can also have no player at all, when a script does
everything.

There is also an area to look around in, `--scene landing-bay`. All of its parts were designed by Claude in 3D Builds, imported, and
put together over MCP: walls, gate, power core, crates and lamps. For the picture, ray tracing and full-size smoothing were on
(`--quality ultra --upscale native --rays`).

![A sci-fi landing bay at sunset with a glowing power core, wet floor plates and a great broken ring in the sky](docs/landing-bay.jpg)

## Drawn anime, in 2D

Games can also be made of drawings: painted layers at different depths, and characters in flat parts that bend, blink and run.
Hair is grown strand by strand from a few guide lines, shaded on the graphics card, and swings with every step. Grass, petals and cloth move in the wind.
The sun, soft shadows and lamps fall on the drawings too, so they look round, get bright edges and change with the time of day.
Try it with `--scene summer-road` and `--scene summer-road-dusk`. All of its art was painted by code, in `tools/drawn-art`, so it is free to use like the rest.

![A girl with long blue hair runs along a stone road above a seaside town, between cherry trees](docs/anime/summer-road.jpg)

![The same road at dusk, lit by paper lanterns](docs/anime/summer-road-dusk.jpg)

**Make your own characters from a few settings.** Choose the face, eyes, hair, clothes and armour on the Characters page, or let an AI tool do it.
Begin with one of six ready characters in a bold ink style, or with a plain one. For clothes that nobody has yet, ask your AI tool: it makes them with [Blender](https://www.blender.org), which is free, and they become part of your own project. You switch that on once in the settings, and each script is kept beside its piece for you to read.
The engine draws the character by itself, with bones and animations, and shows every change at once. No art, models or downloads are needed.

![Four characters side by side: a pale warden, a knight in dark armour, a mage in blue and a scout in green](docs/anime/characters.jpg)

![The Characters page: a character on a turntable, with its settings beside it](docs/anime/character-editor.jpg)

The levels `fallen-keep` and `fallen-keep-red` show a dark fantasy world made the same way: ruins, dry grass, mist and a citadel on the horizon.

![A warden with long pale hair runs past ruins and golden trees, with a dark citadel behind them](docs/anime/fallen-keep.jpg)

![The same place under a red sky with a black sun](docs/anime/fallen-keep-red.jpg)

![The traveller from close up, with fine strands of shining hair](docs/anime/traveller.jpg)

## In every graphics style

21 ready-made styles, and any scene can use any of them. Pick one on the Looks page or ask your AI tool for the look you want
in your own words, then change any of its settings and save it as your own. These are the starter games, each in a few of them.

| `realistic-day` | `golden-hour` | `overcast` | `moonlit-night` |
| :-: | :-: | :-: | :-: |
| <img src="docs/styles/realistic-day.jpg" alt="The village in the realistic-day style"> | <img src="docs/styles/golden-hour.jpg" alt="The village in the golden-hour style"> | <img src="docs/styles/overcast.jpg" alt="The village in the overcast style"> | <img src="docs/styles/moonlit-night.jpg" alt="The village in the moonlit-night style"> |
| Lifelike clear daylight | Low evening sun and long shadows | Soft grey daylight | Blue moonlight, stars and lamps |
| **`rainy-neon`** | **`winter`** | **`space`** | **`dark-hall`** |
| <img src="docs/styles/rainy-neon.jpg" alt="The city street in the rainy-neon style"> | <img src="docs/styles/winter.jpg" alt="The village in the winter style"> | <img src="docs/styles/space.jpg" alt="The moon base in the space style"> | <img src="docs/styles/dark-hall.jpg" alt="The dungeon in the dark-hall style"> |
| Wet city night with mirrors in every puddle | Falling snow that lies on everything | Hard sun, black sky, no air | Dark, misty and lit by lamps |
| **`cartoon`** | **`comic-ink`** | **`hand-painted`** | **`low-poly`** |
| <img src="docs/styles/cartoon.jpg" alt="The platformer in the cartoon style"> | <img src="docs/styles/comic-ink.jpg" alt="The city street in the comic-ink style"> | <img src="docs/styles/hand-painted.jpg" alt="The forest in the hand-painted style"> | <img src="docs/styles/low-poly.jpg" alt="The sky islands in the low-poly style"> |
| Clean colours, two steps of light, outlines | Black ink on paper | Soft brush strokes | Flat facets and plain colours |
| **`retro-pixel`** | **`noir`** | **`horror`** | **`dreamy-pastel`** |
| <img src="docs/styles/retro-pixel.jpg" alt="The platformer in the retro-pixel style"> | <img src="docs/styles/noir.jpg" alt="The city street in the noir style"> | <img src="docs/styles/horror.jpg" alt="The dungeon in the horror style"> | <img src="docs/styles/dreamy-pastel.jpg" alt="The sky islands in the dreamy-pastel style"> |
| Big pixels and few colours | Black and white film | Sickly, dark and foggy | Pale, glowing and soft |
| **`anime`** | **`dark-anime`** | **`anime-2d`** | **`red-moor`** |
| <img src="docs/styles/anime.jpg" alt="An anime heroine with white hair and shoulder armour below a red gate and cherry trees"> | <img src="docs/styles/dark-anime.jpg" alt="An anime wanderer with white hair, a red cape and shoulder armour among ruins"> | <img src="docs/anime/summer-road.jpg" alt="A drawn seaside road in the anime-2d style"> | <img src="docs/anime/red-moor.jpg" alt="A wanderer in red grass in the red-moor style"> |
| Drawn faces and hair among real cloth, bark and grass | Inked figures among cold ruins, coloured haze and drifting embers | Drawings in layers with real light, for 2D games | Red grass, black rock and a fire behind the horizon |
| **`crimson-hall`** | | | |
| <img src="docs/styles/crimson-hall.jpg" alt="A pale queen with a dark crown and a mask of red shards in a candlelit stone hall, in front of a glowing red eye"> | | | |
| Candlelight in a great dark hall | | | |

## What it does

- **Open worlds.** Land up to 8 km wide: choose mountains, a valley, a canyon or dunes, then raise, smooth, flatten and paint it with
  brushes, lead roads through it and plant forests, by hand or with AI. Only what is near the player is drawn, solid and alive.
- **Building blocks.** About 150 detailed pieces, from timber houses, trees and mountains to shop fronts, cars, dungeon walls and
  space domes, in several variants. They fit every style. Place one, a row, or a thousand scattered ones in a single step.
- **Everything for a shooter to start with.** Fifteen weapons and three gadgets in five finishes, gloved hands, and over 30 pieces for
  maps, all original and made in code. Press one on the Weapons shelf and the player holds it: aiming, recoil, scopes, reloading,
  switching, hits and the display are done, and every number can be changed. Your AI tool does the same with one change.
- **A studio for music and sound effects.** Open the Music page, or press F2. Arrange clips, write notes with the mouse or the computer
  keyboard, choose from over 50 instruments, and mix with room, echo and effects. Everything is worked out by the engine, so there
  are no recordings and no licences to mind. Two tracks and 14 effects are ready to use and to change. Games play them by name, and
  music changes over smoothly. AI tools can write, measure and change every note too.
- **Sound without any work.** 55 built-in sounds, made by the engine itself: steps that suit the ground, landings, impacts, doors, coins,
  rain, wind and echo indoors. Your own WAV, OGG, MP3 and FLAC files go in a `sounds` folder.
- **Visual effects you design yourself.** 44 are ready: fire, explosions, lightning, portals, healing, weather and more. Open the
  Effects page to take one apart or start your own: layers on a timeline, curves and colours over a particle's life, trails and bolts,
  with light, sound and a shake of the view. Give one to an object, or start it from a script with one line. The graphics card works
  out every particle by itself, and your AI tool can design them too.

  ![The Effects page](docs/effects.jpg)
- **Movement that feels good from the start.** Forgiving jumps, quick starts and stops, soft cameras, and a walking, running and
  jumping character with eight outfits. All of it can be tuned or replaced.
- **Fast movement at the flick of a switch.** Dashes on the ground and in the air, long jumps out of them, slides, jumps
  off walls, climbing over ledges and sliding on from them, dives, a grappling hook and cables to ride, all tied together by stamina and by speed that carries over from one move to the next. Running
  along walls, rolls and gliding can be switched on too, and 26 sliders make it yours. Try it with `--game rooftop-run`.
- **Enemies that think:** they patrol, see and hear, find their way around walls, call each other, take cover, surround you,
  search when they have lost you, and go home again. Four kinds, or any character of your own. AI tools place and test them too.
- **Lanes, towers and champions.** One command, or one card on the shelf, makes a whole map for two sides, as in a MOBA: one to four
  lanes, bases, towers, troops in waves, creatures, a shop, a small map, and champions with four abilities each that you change without
  code. You play one of them and the computer plays all others, on both sides. Try it with `--game gaslight-lanes`.
- **The traditional MOBA too,** seen from above and played with the mouse: click to walk and attack, aim four abilities, strike the last blow for gold, buy things,
  and watch a small map of three lanes, woods and a river. Five against five, with nine champions played by the computer. Try it with `--game rune-vale`.
- **Ready-made scripts** for coins, keys, doors, springs, moving and crumbling platforms, checkpoints, creatures, talking
  people and goals. Give one to an object and it works.
- **Lifelike light.** Sun and sky, bounced light, soft shadows, reflections, light shafts, fog, rain and snow, and
  materials with real roughness and metal. Or none of that: the drawn styles use the same renderer.
- **Realistic materials by default.** Every surface is physically based (PBR), with 18 more ready ones such as marble, leather
  and rusty metal, and a finish for single things: lacquer, velvet, wax or a soap bubble. Untick it for a new game, or ask your
  AI tool for plain colours.
- **Nearly 100 graphics options in one place.** The Graphics page has what high-end games offer, by the names you know: ambient
  occlusion, screen space global illumination, contact shadows, parallax mapping, motion blur, lens flares, edge wear, panel
  seams, decals, procedural clutter, ACES tone mapping and many more. HDRI panoramas can light a scene. Each tells what it costs, and costs nothing while it is off. AI tools can change all of them.

  ![The Graphics page](docs/graphics.jpg)
- **Faster on any graphics card.** Upscaling draws at a smaller size and scales up sharply. NVIDIA Reflex lowers input delay.
  [NVIDIA DLSS](#dlss) can be added.
- **Large scenes.** Models get simpler far away, by themselves and without a visible change. What stands behind walls is
  skipped, and very large models are cut into pieces so that only the part in view is drawn.
- **Ray tracing as an option**, for exact shadows and reflections on cards that can do it.
- **Discord.** Show what a player is doing and how big their group is, with invites and join requests, from a few lines of script.
- **Four quality levels** for slow and fast computers. See [how fast it is](#how-fast-it-is).
- **Models from almost anywhere.** GLB, glTF, FBX, OBJ and STL, with their pictures and materials, so models from
  [Fab](https://www.fab.com) and similar sites work when they come in one of those formats. Drop a file on the window, use
  Import a model in the scene's menu, or ask your AI tool. Material picture sets work too.
  Characters keep their skeleton and animations: they stand, walk, run and jump by themselves as they are moved, and scripts
  play the rest. More animations for the same skeleton, such as those from Mixamo, can be added from separate files.
- **Thousands of real objects.** The Assets page has all of NVIDIA's [SimReady](https://huggingface.co/spaces/nvidia/simready-central)
  collection: robots, furniture, tools, kitchens, hospitals. Doors, drawers, wheels and robot arms really move: pull at them with the mouse,
  then put them in your scene. Each is downloaded from its maker when you pick it and made light enough for games. Most may be used in games
  that you sell if you name the maker, which exported games do by themselves in `CREDITS.txt`.
- **Game scripts** in [Luau](https://luau.org), a small and fast language. They reload while you play.
- **Motions.** Over 200 movements come along: walks, runs, turns, vaults, sitting down, opening doors, waving. The Motions page shows all of
  them moving. Cut, join, mirror and slow them down, put a wave over a walk, bend single joints, make steps for any speed, or import a
  recording (BVH, FBX, GLB), and give the result to anybody with arms and legs. AI tools can do all of this too.
- **Cutscenes.** The Cutscenes page has a camera, actors, words and sounds on one timeline. Characters walk, act and speak, and the game goes on
  from where the cutscene ends. Try `--scene uninvited`.
- **Bodies with weight.** Feet fit stairs and slopes, and anyone can be knocked over, fall by physics and get up again.
- **Everything in one window.** Scene, characters, motions, looks, graphics, blocks, assets, effects, menus, cutscenes, music, controls and live AI tests are pages of one program, light or dark.
  Drag blocks into the scene, move, turn and size them, and press Play or F1 to walk through it at once.
- **Your game as its own program.** Press Export, choose a name and an icon, and send the exe to friends or put it on Steam. Players
  need nothing else. Play tests any scene with one press before, and AI tools can do all of this too.
- **Physics** at a fixed 120 steps a second, with mouse input read every frame.
- **Games for Roblox.** Build the map here, write Roblox's own Luau in an editor that finds mistakes, press Play to try it at once, and
  get a real Roblox place. With 15 ready-made scripts and five starter games, among them an obby and a tycoon.
- **Works with AI tools.** They can start a game from a starter, build scenes, choose styles, write and test scripts, play,
  take screenshots and measure speed over MCP.
- **Models from Claude.** [3D Builds](https://claude.ai) exports come in with their parts, colours and real sizes.

![The Scene page, with a list of all objects, a shelf of building blocks and the settings of the one that is selected](docs/editor.jpg)

![The Looks page in the dark theme, with pictures of the graphics styles and a dial for the sun](docs/looks.jpg)

![The Blocks page, with pictures of the building blocks and a turntable](docs/blocks.jpg)

![The Land page: a brush on a wide valley with autumn trees, the kinds of ground beside it and ready landscapes below](docs/land.jpg)

![The Cutscenes page: a character speaks in front of the camera, with everything that happens on a timeline below](docs/cutscenes.jpg)

## How fast it is

Average FPS, with the average of the slowest 1% of frames in brackets, at 2560x1440 on an RTX 5070 Ti and a
Ryzen 9950X3D. Drawn without a window, one run of two seconds each, while other programs were open, so expect some
differences. The village has 4.2 million triangles, and the city street is wet and full of lamps.

| Quality | First room | Village | City street |
| --- | --- | --- | --- |
| Low | 1,605 (703) | 527 (330) | 580 (333) |
| Medium | 1,173 (553) | 419 (289) | 514 (325) |
| High, the default | 803 (464) | 398 (283) | 408 (264) |
| Ultra | 573 (375) | 336 (242) | 290 (160) |

At high quality, with the options in the editor's Performance panel:

| | First room | Village | City street |
| --- | --- | --- | --- |
| High | 803 | 399 | 407 |
| Upscaling: quality | 1,176 | 505 | 671 |
| Upscaling: performance | 1,532 | 659 | 860 |
| Ray tracing | 667 | 302 | 313 |
| Ray tracing, upscaling: quality | 973 | 458 | 527 |

Only what can be seen is drawn, and a shadow is only drawn again when something moves in it. Shadows far away are renewed
30 to 60 times a second.

In the old town with upscaling, the driver measured 1.9 to 2.1 ms from input to finished picture with Reflex, and 3.9 to 4.6 ms without.

| Reflections without ray tracing | With ray tracing |
| :-: | :-: |
| <img src="docs/rays-off.jpg" alt="A wet town square at night. Reflected lamps are too bright and in the wrong place"> | <img src="docs/rays-on.jpg" alt="The same square with ray tracing. Lamps are mirrored in the right place"> |

`railshot.exe --fullscreen --bench 8 --quality low` measures your own computer.

## DLSS

DLSS builds a large picture out of small ones with a network that NVIDIA trained, on RTX cards. Things that move stay cleaner
than with Railshot's own upscaling. It is not faster: at 2560x1440 it takes about 0.9 ms a frame on an RTX 5070 Ti, and
Railshot's own way 0.2 ms.

![The same view with a sliding camera: full size, Railshot's own upscaling with trails behind thin things, and DLSS without them](docs/dlss.jpg)

*Left: drawn at full size, standing still. Middle and right: a quarter of the pixels, with Railshot's own upscaling and with DLSS, while the camera slides at 6 metres a second.*

| Average FPS in the village, high quality | 2560x1440 | 3840x2160 |
| :-- | --: | --: |
| Full size | 384 | 244 |
| Upscaling: quality | 516 | 328 |
| Upscaling: quality, DLSS | 371 | 234 |
| Upscaling: performance | 648 | 395 |
| Upscaling: performance, DLSS | 411 | 255 |

These are averages of two runs, measured later than the tables above. DLSS pays off in speed where drawing a frame takes much longer
than here.

NVIDIA's files can't be part of an open source project, so you add them yourself:

1. Download the [DLSS SDK](https://github.com/NVIDIA/DLSS) 310.7 and read its licence. Only use it if you agree to it.
2. Build with it. The build puts `nvngx_dlss.dll` next to the program.

   ```powershell
   $env:DLSS_SDK = "C:\path\to\DLSS"
   cargo build --release -p railshot --features dlss
   ```
3. Start with `--upscale quality --dlss on`, tick DLSS in the editor, or ask your AI tool for it.

NVIDIA's library takes a few seconds to start. Until then, on other cards, or when the file is missing, Railshot's own
upscaling does the work. It needs Vulkan. NVIDIA's library tells NVIDIA
which card, driver and program it runs with. If you give a game with DLSS to others, the licence asks for a notice in it:
see section 9.5 of the DLSS Programming Guide in the SDK.

## Get started

You need Windows 10 or 11 and a graphics card with Vulkan or DirectX 12.

1. Download `Railshot-Setup` from the [latest release](https://github.com/camwooloo/Railshot/releases/latest) and open it. It installs for
   you alone, so Windows doesn't ask for an administrator. The installer isn't signed yet, so Windows may warn about an unknown
   publisher: choose More info, then Run anyway.
2. Press **Connect to Claude** at the top right. This adds Railshot to Claude Code and to the Claude app, whichever you have.
3. Pick a kind of game, a theme and a feeling, and copy the sentence for Claude. Or start one of the ready-made games.

![The start window of Railshot, with a sentence to ask Claude for and pictures of games to begin with](docs/start/start-light.jpg)

<img src="docs/start/start-dark.jpg" width="100%" alt="The start window in its dark theme">

Your games are in `Railshot\My game` in your user folder, with all examples. Updates and uninstalling never touch them.
Railshot looks for new versions here on GitHub, downloads them in the background, and puts them in the next time you open it.
You can turn that off in the settings.

### Or build it yourself

You need [Rust](https://rustup.rs) as well.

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
| Q, Ctrl | Dash and slide, in games with fast movement. With a gamepad: RB and B |
| F1 | Switch between playing and the editor |
| Left stick, right stick, A | The same with a gamepad: walk, look around, jump |
| F2 | In the editor: music and sound effects, and back to the scene |
| F11 | Full screen |
| Ctrl+S | Save the scene in the editor |

`railshot.exe --game village-quest` starts one of the games above, `--style cartoon` with it changes the look, and
`railshot.exe --help` lists all options.

## Use it with an AI tool

With the installed program, press **Connect to Claude** and start a new chat. If you built Railshot yourself, the project has an `.mcp.json`, so [Claude Code](https://claude.com/claude-code) finds the server when you
open this folder. Approve the `railshot` server, then ask for something like "make a small platformer in a snowy village,
and show me", or "make this look like a cosy autumn evening". For other MCP programs, use `target\release\railshot-mcp.exe` as a stdio server.

AI tools never get in your way: the engines they start have no window and no sound. All you see is one icon in the system tray.

### Many tests at once

An AI tool can try several things at the same time, such as "check that all five levels can be finished". Each test has an engine of
its own, and several AI tools can work side by side.

![The small window above the tray icon, light, dark and with nothing running: a live picture of each running test, what it is doing, and buttons to open or stop it](docs/tests.jpg)

- **Click the tray icon** to see all of them live. Click a picture to look inside or join in. Close that window and the test goes on.
- **Light on your PC:** a test only uses the graphics card while it needs pictures, and gives its memory back afterwards.
  Everything else on your PC goes first.
- **When you play a game**, tests hold back: fewer start, and they draw one at a time with gaps in between.
- **Speed is measured one test at a time**, while the others rest and nothing else keeps the graphics card busy, so numbers stay fair.
- You choose how many may run at once in the same window. Tests that an AI tool forgot close after half an hour, and
  unsaved changes are kept in a file of their own.

The server only talks to the engine on your own computer, with a new secret key each time the engine starts.

## Menus and displays

![The Menus page: parts to add and layers on the left, a title screen over the game in the middle, and its themes on the right](docs/menus.jpg)

Pull buttons, bars, hearts, sliders and slots onto the screen over your own game, and press **Try it** to use them. Seventeen screens are ready to change, from a title screen to a shop,
and nine themes make them fit any style. Every menu works with mouse, keys and gamepad by itself, and each game has a pause menu, settings and saved games from the start.

```lua
menu.set("health", 64)                   -- bars and words on the displays follow
menu.show("shop")
on("press", function(p)
  if p.id == "buy" then save.data.gold -= 5 end
end)
```

### Animated badges

![The badge editor: shapes and layers on the left, a badge with gold wings and a crown in the middle, its timeline below](docs/badges.jpg)

![Four rank badges that snap together, flash and throw sparks](docs/moves/badges.gif)

Ranks, medals and logos that snap together, flash and throw sparks. Stack shapes, choose from twenty metals and gems, and move everything on a timeline, or press **Ready timeline** and it builds itself up.
Fifteen badges are ready to change, and AI tools can make new ones. One line plays one in your game:

```lua
menu.show("rank-up", { badge = "rank-gold", rank_title = "Gold" })
```

### Skins for weapons

![The Weapons page: skins on the left, a rifle of night glass in the player's hands, and a timeline with everything it does](docs/weapons.jpg)

![A rifle with a starry skin is taken out and looked at, while rings with small planets turn around its muzzle](docs/moves/skin.gif)

A skin is more than a colour. Its patterns move and glow, parts of it fly and turn, and it brings its own way of being taken out, looked at, loaded and fired, up to a finish for the last knock-out.
Change all of it on a timeline on the Weapons page and see it in the player's hands, or let an AI tool make one. Small charms can hang on every weapon, animated banners count knock-outs, and voices speak up.

```json
{"op": "weapons", "list": ["rifle", "knife"], "skin": "night-orrery", "charm": "tea-robot", "voice": "pocket-robot"}
```

## Saved games, keys and gamepads

![The Controls page: everything a player can do on the left, a keyboard and a mouse, and the keys of the chosen action](docs/controls.jpg)

The Controls page lists everything a player can do. Press the key or the gamepad button you want for it, and that is all. What you hold lights up in the picture.
Players can change the buttons for themselves, and turn rumble, volume and speed up or down. Gamepads for Xbox, PlayStation and Nintendo are supported, with the right words for each.

Saving keeps the whole game: where everyone stands, what was opened, taken or pushed, and what your scripts want to remember.

```lua
if input.pressed("use") then save.write("slot1", {label = "By the lake"}) end
save.load("slot1")
save.data.gold = 7                       -- goes along to every scene and into saved games
text("hint", input.label("use") .. " to talk")   -- E, or X on a gamepad
```

The ready-made script `checkpoint` saves by itself, and your AI tool can change buttons, save and load as well.

## Discord in your game

1. Make an application at [discord.com/developers](https://discord.com/developers/applications) and copy its application id.
2. Put it on the Scene page under Discord, with nothing selected, or ask your AI tool to do it. Friends now see what you play while the window is open.
3. For more, say it in a script:

```lua
discord.show{details = "Level 3", state = "Looking for a way out"}
discord.party{id = "room-7", size = 2, max = 4, code = "secret"}   -- lets others join
on("discord_join", function(code) print("bring this player to " .. code) end)
```

An invite hands your code to the other player's game. Connecting the players is up to the game, because the engine has no
multiplayer of its own yet.

## Where things are

`crates/engine` is the engine and editor, `crates/mcp` is the MCP server, `crates/front` is the home page and the style
of the program, and `crates/start` installs, updates and opens it. `installer` makes the setup program. `scenes`, `scripts`, `models`, `materials` and
`sounds` hold the examples, and your own.
[PLAN.md](PLAN.md) has the design choices and what comes next.
[CONTRIBUTING.md](CONTRIBUTING.md) explains how to help.

## Built on

[wgpu](https://wgpu.rs), [winit](https://github.com/rust-windowing/winit), [Rapier](https://rapier.rs),
[Kira](https://github.com/tesselode/kira), [egui](https://github.com/emilk/egui), [Luau](https://luau.org) through
[mlua](https://github.com/mlua-rs/mlua), [ufbx](https://github.com/ufbx/ufbx), [gltf](https://github.com/gltf-rs/gltf) and the
[Rust MCP library](https://github.com/modelcontextprotocol/rust-sdk). The movements on the Motions page are made with
[Ajian Motion](https://github.com/Ajian-Motion/ajian-motion) ([MIT license](crates/engine/src/motion/LICENSE-AJIAN-MOTION.txt)).

## License

Under either the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as you prefer.
Unless you say otherwise, anything you contribute is licensed the same way, without extra terms.
