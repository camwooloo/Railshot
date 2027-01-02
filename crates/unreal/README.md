# railshot-unreal

Reads games that were packaged with Unreal Engine 4 and 5, for bringing your own games into Railshot: the list of types (`.usmap`)
from the program itself, `.pak` and `.utoc` archives, packages, models, pictures, materials, levels, animations and sounds. It also writes Blueprints as readable text, and the outline of a game's own C++.

Only for games that you made or have the rights to. Encrypted archives need the key that you gave your project. Nothing here looks for keys.

The code is our own. How the formats are laid out was learned from these projects, with thanks:
[repak](https://github.com/trumank/repak) (MIT or Apache-2.0), [retoc](https://github.com/trumank/retoc) (MIT), [jmap](https://github.com/trumank/jmap) (MIT)
and [CUE4Parse](https://github.com/FabianFG/CUE4Parse) (Apache-2.0). Packed animations follow the
[Animation Compression Library](https://github.com/nfrechette/acl) (MIT). Bink Audio was worked out from the packed data itself.

The feature `oodle` reads Oodle's compression with `oozextract`. That library is a port of `ooz`, which is under the GPL 3.0, so programs built with the feature are too. It is off by default.

Unreal Engine is a trademark of Epic Games. This project has nothing to do with Epic Games.
