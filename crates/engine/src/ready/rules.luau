-- The usual rules of a game, for a whole scene: counts what is found, keeps hearts and checkpoints,
-- brings the player back after a fall, and ends the game at a goal. Works together with the scripts
-- coin, key, goal, checkpoint, hazard, foe, enemy and talk. Set player.data.max_hearts to change the hearts.
local found, total, streak, last = {}, {}, 0, -10
local safe, facing = player.position, player.yaw
local hearts, careful, over = nil, 0, false
local enemies, most = 0, 0
local icons = { coin = "coin", gem = "gem", star = "star", heart = "heart", mushroom = "mushroom" }
local said = 0
-- The display hud-rules shows all of this. A screen of the same name in your project takes its place.
menu.show("hud-rules", { counts = {}, hearts = 0, max_hearts = 0, say = "", finished = 0 })

local function counters()
    local all = {}
    for kind, many in total do
        table.insert(all, { name = kind, icon = icons[kind] or "star", have = found[kind] or 0, all = many })
    end
    if most > 0 then
        table.insert(all, { name = "enemies", icon = "target", have = most - enemies, all = most })
    end
    table.sort(all, function(a, b) return a.name < b.name end)
    menu.set { counts = all, hearts = hearts or 0, max_hearts = if hearts then player.data.max_hearts or 3 else 0 }
end

local function say(words, seconds, color)
    menu.set("say", words)
    menu.change("hud-rules", "say-words", { color = color or "#ffffff" })
    said += 1
    local mine = said
    after(seconds, function()
        if said == mine then menu.set("say", "") end
    end)
end

local function back()
    player.velocity = vec(0, 0, 0)
    player.position = safe + vec(0, 0.1, 0)
    player.yaw = facing
    careful = time() + 1.5
    sound("teleport", { volume = 0.6 })
end

on("expect", function(what)
    total[what.kind] = (total[what.kind] or 0) + what.value
    counters()
end)

on("found", function(what)
    found[what.kind] = (found[what.kind] or 0) + what.value
    streak = if time() - last < 1.3 then math.min(streak + 1, 12) else 0
    last = time()
    -- Each one in a row sounds a little higher.
    sound(if what.kind == "coin" then "coin" else "gem", { pitch = 2 ^ (streak / 12) })
    counters()
    if total[what.kind] and found[what.kind] == total[what.kind] and total[what.kind] > 1 then
        after(0.35, function() sound("power_up") end)
        say("You found them all!", 2.5, "#ffe27a")
        send("all_found", what.kind)
    end
end)

on("danger", function()
    hearts = hearts or player.data.max_hearts or 3
    counters()
end)

on("hurt", function(from)
    if over or time() < careful then return end
    careful = time() + 1.2
    hearts = (hearts or player.data.max_hearts or 3) - 1
    sound("hurt")
    camera.shake(0.7)
    if hearts <= 0 then
        hearts = player.data.max_hearts or 3
        sound("lose")
        say("Try again!", 1.8, "#ff8f9c")
        back()
    elseif from then
        local away = player.position - from
        away = vec(away.x, 0, away.z)
        if vector.magnitude(away) > 0.01 then
            player.velocity = vector.normalize(away) * 7 + vec(0, 4.5, 0)
        end
    end
    counters()
end)

on("heal", function(n)
    if hearts then hearts = math.min(hearts + n, player.data.max_hearts or 3) end
    sound("heal")
    counters()
end)

on("checkpoint", function(place)
    safe, facing = place, player.yaw
    say("Checkpoint", 1.4, "#a8f0b4")
end)

on("say", function(what)
    say(what.words, what.seconds or 2)
end)

on("enemies_left", function(n)
    local fewer = n < enemies
    enemies, most = n, math.max(most, n)
    counters()
    if fewer and n == 0 and not over then
        after(0.6, function() sound("power_up") end)
        say("All of them are beaten!", 2.5, "#ffe27a")
    end
end)

on("goal", function(what)
    if over then return end
    if what.needs then
        local left = 0
        for kind, all in total do left += all - (found[kind] or 0) end
        if left > 0 then
            sound("cancel", { volume = 0.6 })
            say(`{left} still to find`, 1.8)
            return
        elseif enemies > 0 then
            sound("cancel", { volume = 0.6 })
            say(if enemies == 1 then "One enemy is left" else `{enemies} enemies are left`, 1.8)
            return
        end
    end
    over = true
    sound("win")
    burst(player.position + vec(0, 1.2, 0), { count = 40, speed = 6, color = "#ffd85a" })
    say(what.words or "You made it!", 60, "#ffe27a")
    menu.set("finished", time())
    if what.next then after(3, function() load_scene(what.next) end) end
end)

function update()
    if player.exists and player.position.y < safe.y - 18 then back() end
end

function saving()
    return { enemies = enemies, most = most, found = found, safe = safe, facing = facing, hearts = hearts, over = over }
end

function loaded(s)
    if s then
        enemies, most = s.enemies or 0, s.most or 0
        found, safe, facing, hearts, over = s.found, s.safe, s.facing, s.hearts, s.over
    end
    streak, last, careful = 0, -10, 0
    counters()
end
