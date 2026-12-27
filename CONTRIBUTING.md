# Helping with Railshot

Bug reports, ideas and pull requests are welcome. For something big, open an issue first, so that we can
agree on the approach before you spend time on it. [PLAN.md](PLAN.md) shows what comes next.

## Before you send a change

1. Run `cargo test`. It is quick and needs no window.
2. If you touched the renderer or anything that runs every frame, compare speed before and after, in the
   release build with the same size and settings. Repeat each run a few times:

   ```powershell
   .\target\release\railshot.exe --fullscreen --bench 8 --mute
   ```

   Put both results in the pull request, with your graphics card and processor.
3. Keep each pull request to one subject.

## Rules for speed

- No work per frame for things that haven't changed.
- One draw call for each kind of shape, however many copies there are.
- When a feature and the frame rate conflict, the feature gets a cheaper form.

## Bug reports

Please include what you did, what happened, your Windows version and graphics card, and the scene file if
it matters. Try `--backend dx12` too, and say whether that changes anything.
