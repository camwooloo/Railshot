# How the art of the 2D anime level is made

The pictures of `scenes/summer-road.json` are painted by these scripts. They need Node 22.2 or newer and nothing else.
Run them from this folder:

```
mkdir pics
node hair.mjs                                        # checks the hair and writes a preview, girl.svg
node export.mjs ../../models/traveller               # the traveller: bones, parts, hair and animations
node clouds.mjs 1 1500 900 pics/cloud1.png           # seed, width, height, file
node clouds.mjs 4 1300 420 pics/cloud2.png bank
node clouds.mjs 9 700 260 pics/cloud3.png bank
node tree.mjs 1 && node tree.mjs 8 1000 1100 pics/tree2.png
node tree.mjs 6 1000 1050 pics/cherry.png tree cherry
node tree.mjs 3 1600 520 pics/wood.png wood far
node tree.mjs 5 700 330 pics/bush.png bush
node sea.mjs                                         # sea, mountains, light, road, wall and blocks
node build.mjs ../../models                          # puts everything into models, with the houses, props and grass
node scene.mjs                                       # scene.json: the changes that build the level, for change_scene
node scene.mjs dusk                                  # dusk.json: the same road at dusk, with lamps and lanterns
```

Other seeds give other clouds and trees. `paint.mjs` is the small painter that all of them use.
