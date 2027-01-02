-- A champion for games with lanes: shots, four abilities, levels, money, falling and coming back. The same script for the player and for those that the computer plays.
-- Put it on a figure that can walk. If that is the player's `body`, the player plays it, otherwise it finds its own way, fights, retreats and buys. Needs the script lanes.
-- Settings in data: team ("player" or "enemy"), name, lane (where the computer starts), skill (0 easy to 1 hard, 0.5), health (560), regen (3), speed (6, for the computer),
-- attack {damage = 12, rest = 0.2, clip = 20, reload = 1.7, range = 42, speed = 70, size = 0.13, color}, and abilities, a list of up to four:
-- {name, icon, about, does, damage, cooldown, range, radius, seconds, level, color, effect, animation, slow, stun, wait, speed}. level: from which level it can be used (5 for the fourth).
-- does: bolt (flies ahead, bursts with a radius), blast (strikes the ground at a place after wait), zone (a place that hurts for some seconds), dash (rushes ahead and hurts on the way),
-- shield (takes damage for some seconds, for friends nearby too with a radius), heal (the same with health), pull (drags somebody near).
-- SEEN FROM ABOVE, in a match whose `view` is "above", everybody walks by orders: send("order", {object = id, kind, to, target, n}). kind is move (to a place), attack (target, an id),
-- attack_move (to a place, fighting on the way), cast (ability n at the place `to`), recall (home after four seconds) or stop. The script `above` gives them for the player, `mind` for the computer.
-- There an attack strikes whoever it is meant for (range in metres, 2 for fists), abilities cost mana (`cost`) and are learned with a point for each level: send("learn", {object = id, n = 1}).
-- Settings only for that: mana (300) and mana_level (45).
-- Keys: the actions primary, ability_1 to ability_4 and market. Other scripts can send("hit", ..), send("heal", {object, amount}) and send("earn", {object, amount}).
local set = self.data
local body = self
local function is_you() return player.body ~= nil and player.body.id == body.id end
local you = is_you()
-- The player walks as this figure. Seen from above there is no such player, and the figure walks by orders.
local steered = you and player.exists
local team = set.team or (if you then "player" else "enemy")
local skill = math.clamp(set.skill or 0.5, 0, 1)
local SHOT = { damage = 12, rest = 0.2, clip = 20, reload = 1.7, range = 42, speed = 70, size = 0.13 }
for k, v in set.attack or {} do SHOT[k] = v end
local color = SHOT.color or set.color or (if team == "player" then "#ffc06a" else "#6affd8")
local USUAL = {
    { name = "Lamp oil", icon = "flame", does = "bolt", damage = 70, cooldown = 8, radius = 3, speed = 32, about = "A burning flask that bursts" },
    { name = "Rush", icon = "bolt", does = "dash", damage = 45, cooldown = 11, range = 9, about = "Rushes ahead and hurts whoever stands in the way" },
    { name = "Warding light", icon = "shield", does = "shield", damage = 160, cooldown = 18, seconds = 5, about = "Takes harm for five seconds" },
    { name = "Falling star", icon = "star", does = "blast", damage = 240, cooldown = 60, range = 32, radius = 6, wait = 0.9, stun = 0.8, effect = "explosion", about = "Strikes a whole square" },
}
local abilities = {}
for i, a in set.abilities or USUAL do
    if i > 4 then break end
    local b = { icon = "star", does = "bolt", damage = 60, cooldown = 10, range = 25, seconds = 4, level = if i == 4 then 5 else 1, color = color, name = `Ability {i}` }
    for k, v in a do b[k] = v end
    abilities[i] = b
end

local field = player.data.field or { all = {}, turns = {}, left = 0 }
player.data.field = field
local all = field.all
local home, turned = self.feet, self.rotation.y
if steered then home = player.position end
local u = {
    who = body, kind = "champion", team = team, name = set.name or body.name, you = you or nil, at = home, tall = body.tall, wide = 0.45, aim = 0.62,
    max = set.health or 560, money = set.money or 0, total = 0, level = 1, items = {}, gives = {}, kills = 0, deaths = 0, helped = 0,
    xp = 0, ready = { 0, 0, 0, 0 }, ranks = { 0, 0, 0, 0 }, points = 1, max_mana = set.mana or 300, abilities = abilities, shield = 0, shield_until = 0, back_at = 0,
}
u.health, u.mana = u.max, u.max_mana
all[self.id] = u
-- Everything for a match that is seen from above.
local A = { on = false, order = { kind = "stop" }, swing = 0, next = 0, look_until = 0, speed = 4.6 }

local now_slow, slow_until, stun_until, boon, boon_until = 0, 0, 0, nil, 0
local clip, reload_until, shot_at, last_shot = SHOT.clip, 0, 0, 0
local hurt_by, trail = {}, nil
local regen = set.regen or 3
local still = false

local function unit(v)
    local m = vector.magnitude(v)
    return if m > 0.001 then v / m else vec(0, 0, 1)
end
local function flat(v) return vec(v.x, 0, v.z) end
local function far(a, b) return vector.magnitude(flat(a - b)) end
local function place(o) return o.at or o.who.feet end
local function lanes() return player.data.lanes end
local function gives(what) return u.gives[what] or 0 end
local function power() return (1 + 0.07 * (u.level - 1)) * (1 + gives("power")) * (if boon == "power" and time() < boon_until then 1.25 else 1) end
local function chest() return u.at + vec(0, u.tall * 0.72, 0) end

-- Animations by what they are for, so that any figure works.
local moves = {}
for _, name in self.animations do moves[string.lower(name)] = name end
local function play(names, how)
    for _, want in names do
        for low, name in moves do
            if string.find(low, want, 1, true) then return body:animate(name, how) end
        end
    end
    return 0
end

-- Who has moves for it fights with the arms while the legs go on walking. Painted heroes strike and cast for what figures of the character
-- maker have moves of their own for, so fast that the blow lands when the shot leaves. Others play what they have with the whole body.
local own = moves.shootright ~= nil and moves.shootleft ~= nil
local arms = own or moves.strike ~= nil
local INSTEAD = { ShootRight = { "strike", 2.2 }, ShootLeft = { "strike", 2.2 }, Throw = { "strike", 2.2 }, CallDown = { "cast", 1.7 }, Ward = { "cast", 1.7 }, LiftUp = { "cast", 1.7 }, Flinch = { "hurt", 1.3 } }
-- The move for this and how fast it goes, or nothing.
local function move(name)
    local has, other = moves[string.lower(name)], INSTEAD[name]
    if has then return has, 1 end
    return other and (moves[other[1]] or moves.strike), if other then other[2] else 1
end
local hand, aim_until, flinched = 1, 0, 0
local function gesture(name, way, speed)
    local has, pace = move(name)
    if not arms or u.hidden or not has then return false end
    body:animate(has, { upper = true, speed = (speed or 1) * pace })
    if way then
        body:aim(way)
        aim_until = time() + 0.9
    end
    return true
end
-- Where a hand is that points along `way`. 1 is the right one, -1 the left.
local function palm(way, side)
    return u.at + vec(0, u.tall * 0.76, 0) + unit(vec(-way.z, 0, way.x)) * 0.2 * side + way * (if arms then 0.72 else 0.45)
end

-- Whether nothing but people stands between two places.
local function clear(from, to)
    local way, left = to - from, vector.magnitude(to - from)
    way = unit(way)
    for _ = 1, 4 do
        local hit = raycast(from, way, left)
        if not hit then return true end
        if not hit.object or not (hit.object == player or all[hit.object.id]) then return false end
        from += way * (hit.distance + 0.8)
        left -= hit.distance + 0.8
        if left <= 0 then return true end
    end
    return false
end

local function shoot(s)
    local M = lanes()
    if not M then return end
    s.team, s.who = team, self.id
    table.insert(M.shots, s)
end

local function level_from(total)
    local n = 1
    while n < 20 and total >= 180 * n ^ 1.35 do n += 1 end
    return n
end
local function needed(n) return 180 * n ^ 1.35 end

-- SHOTS. Returns whether one has left.
local function fire(way)
    if time() < shot_at or time() < reload_until then return false end
    shot_at = time() + SHOT.rest
    last_shot = time()
    clip -= 1
    hand = -hand
    if arms then
        local has, pace = move(if own and hand == -1 then "ShootLeft" else "ShootRight")
        body:animate(has, { upper = true, speed = pace, stays = if own then 0.55 else 0 })
        body:aim(way)
        aim_until = time() + 0.9
    end
    local hurts = SHOT.damage * (1 + 0.05 * (u.level - 1)) * (1 + gives("damage")) * (if boon == "power" and time() < boon_until then 1.25 else 1)
    shoot{ at = palm(way, hand), way = way, speed = SHOT.speed, left = SHOT.range * (1 + gives("range")), damage = hurts * (if you then 1 else 0.55 + skill * 0.3), size = SHOT.size, color = color, big = true, towers = 0.75, width = if you then 0.2 else 0.05 }
    sound("whoosh", { at = u.at, pitch = 1.8 + math.random() * 0.2, volume = if you then 0.45 else 0.3 })
    if you then
        camera.shake(0.035)
        rumble(0.12, 0.05)
    end
    if clip <= 0 then
        reload_until = time() + SHOT.reload
        clip = SHOT.clip
        if you then sound("switch", { volume = 0.5 }) end
    end
    return true
end

-- ABILITIES. `to` is the place that is aimed at, `way` the direction.
local function friends(radius, call)
    call(self.id, u)
    if not radius then return end
    for id, o in all do
        if id ~= self.id and o.team == team and not o.hidden and (o.kind == "champion" or o.kind == "troop") and far(place(o), u.at) < radius then call(id, o) end
    end
end
local function cast(n, way, to)
    local a = abilities[n]
    if not a or u.hidden or time() < u.ready[n] or time() < stun_until then return false end
    if A.on then
        if u.ranks[n] < 1 or u.mana < a.cost then return false end
        u.mana -= a.cost
        u.fights_until = time() + 1
    elseif u.level < a.level then
        return false
    end
    u.ready[n] = time() + a.cooldown * math.max(0.4, 1 - gives("haste"))
    local much = a.damage * power() * (if you then 1 else 0.6 + skill * 0.4) * (if A.on then 0.7 + 0.3 * u.ranks[n] else 1)
    local slow = a.slow and { a.slow, a.slow_seconds or 2 }
    local kind = a.does
    local pose = if kind == "bolt" or kind == "pull" then "Throw" elseif kind == "blast" or kind == "zone" then "CallDown" elseif kind == "shield" then "Ward" elseif kind == "heal" then "LiftUp" else nil
    if pose and arms and not a.animation then
        gesture(pose, if pose == "Throw" or pose == "CallDown" then way else nil, a.pace)
    elseif kind ~= "dash" or a.animation or not arms then
        play(if a.animation then { string.lower(a.animation), "cast" } else { "cast", "strike" }, { speed = a.pace or 1.5 })
    end
    if kind == "bolt" or kind == "pull" then
        sound(if a.radius then "fire-burst" else "magic-blast", { at = u.at, volume = 0.6, pitch = if kind == "pull" then 0.7 else 1.1 })
        -- It flies when the hand lets go of it.
        local function throw()
            if u.hidden then return end
            u.at = if steered then player.position else body.feet
            shoot{ at = palm(way, 1), way = way, speed = (a.speed or 36) * (if A.on then 0.55 else 1), left = a.range, low = A.on or nil, trail = A.on or nil, damage = much, radius = a.radius, size = (a.size or 0.34) * (if A.on then 1.5 else 1), color = a.color, effect = a.effect, slow = slow, stun = a.stun, pull = if kind == "pull" then a.pull or 12 else nil, width = 0.35, big = true, towers = 0.5 }
        end
        if arms then after(0.13, throw) else throw() end
    elseif kind == "blast" or kind == "zone" then
        local mark = effect("spell-mark", to, { size = (a.radius or 4) / 1.6, color = a.color })
        after((a.wait or 0.5) + (if kind == "zone" then a.seconds - 0.5 else 0), function() mark:stop() end)
        sound("magic-charge", { at = to, volume = 0.5 })
        local rounds = if kind == "zone" then math.max(1, math.floor(a.seconds / 0.5)) else 1
        for i = 1, rounds do
            shoot{ unseen = true, at = to + vec(0, 0.4, 0), from = to, wait = (a.wait or 0.5) + (i - 1) * 0.5, left = 0, speed = 0, damage = much / rounds, radius = a.radius or 4, color = a.color, effect = a.effect or (if kind == "zone" then "ice-burst" else "small-blast"), slow = slow, stun = a.stun, towers = 0.5 }
        end
    elseif kind == "dash" then
        local go = unit(flat(way))
        sound("dash", { at = u.at, volume = 0.7 })
        effect("teleport", u.at, { size = 0.6, color = a.color })
        local seconds = 0.28
        if steered then
            player.velocity = go * (a.range / seconds) * 0.75 + vec(0, 3.2, 0)
        else
            body:stop_walking()
            body:shove(go * a.range * (if A.on then 5 else 3.4))
            A.look_until = time() + seconds
        end
        local done, stop = {}, nil
        stop = every(0.04, function()
            for id, o in all do
                if o.team ~= team and not done[id] and not o.hidden and (o.health or 1) > 0 and far(place(o), u.at) < 1.5 + (o.wide or 0.5) and math.abs(place(o).y - u.at.y) < 3 then
                    done[id] = true
                    if you then u.dealt, u.dealt_at = (if time() - (u.dealt_at or -9) < 0.9 then u.dealt else 0) + much, time() end
                    send("hit", { object = id, damage = much, from = u.at, by = team, who = self.id, slow = slow, stun = a.stun, push = go * 6 })
                    burst(place(o) + vec(0, 1, 0), { count = 12, speed = 4, color = a.color })
                end
            end
        end)
        after(seconds + 0.12, stop)
    elseif kind == "shield" then
        sound("power_up", { at = u.at, volume = 0.5, pitch = 1.2 })
        friends(a.radius, function(id) send("ward", { object = id, amount = much, seconds = a.seconds, color = a.color }) end)
    elseif kind == "heal" then
        effect("healing", u.at, { size = (a.radius or 2) / 2, color = a.color })
        friends(a.radius, function(id) send("heal", { object = id, amount = much }) end)
    end
    if you then camera.shake(0.12) end
    return true
end

-- WHAT HAPPENS TO IT
local function unveil()
    if trail then trail:stop() end
    trail = nil
end
local function down(h)
    u.health, u.hidden, u.deaths, u.shield = 0, true, u.deaths + 1, 0
    unveil()
    local wait = math.min(5 + u.level * 1.6 + (if lanes() then lanes().time / 60 else 0), 45)
    u.back_at = time() + wait
    local helpers = {}
    for id, at in hurt_by do
        if time() - at < 9 then helpers[id] = true end
    end
    hurt_by = {}
    send("fallen", { id = self.id, name = u.name, kind = "champion", team = team, at = u.at, by = h.who, helpers = helpers, worth = math.floor(110 + 0.06 * u.total) })
    local push = unit(flat(u.at - (h.from or u.at + vec(0, 0, 1)))) * 4 + vec(0, 2, 0)
    if not steered then body:stop_walking() end
    A.order, A.target = { kind = "stop" }, nil
    if not pcall(function() body:fall(push) end) then play({ "defeat", "death", "die", "fall" }, { hold = true }) end
    if you then
        sound("lose", { volume = 0.5 })
        camera.shake(if steered then 0.6 else 0.2)
    end
    if steered then
        player.enabled = false
        player.velocity = vec(0, 0, 0)
    else
        after(2.5, function()
            if u.hidden then
                effect("teleport", body.position - vec(0, 0.8, 0), { color = color })
                body.visible, body.solid = false, false
            end
        end)
    end
end
local function back()
    u.hidden, u.health, u.mana, u.at = false, u.max, u.max_mana, home
    now_slow, stun_until = 0, 0
    clip, reload_until = SHOT.clip, 0
    body:rest()
    if body.fallen then body:get_up() end
    body.visible, body.solid = true, not steered
    if steered then
        player.position = home
        player.velocity = vec(0, 0, 0)
        player.enabled = not still
        player.yaw = turned
    else
        body:move_to(home + vec(0, body.size.y * 0.5, 0))
    end
    effect("teleport", home, { color = color })
end

on("hit", function(h)
    if h.object ~= self.id or u.hidden or h.by == team then return end
    local much = h.damage * (1 - math.min(gives("armor"), 0.6))
    local by = h.who and all[h.who]
    if by and by.kind == "champion" then
        hurt_by[h.who] = time()
        by.seen_hit = self.id
        by.fights_until, by.attacks_until = time() + 3, time() + 1.5
        u.struck_by, u.struck_at = h.who, time()
        if (by.gives or {}).drain then send("heal", { object = h.who, amount = much * by.gives.drain, quiet = true }) end
    end
    if u.shield > 0 and time() < u.shield_until then
        local taken = math.min(u.shield, much)
        u.shield -= taken
        much -= taken
        if u.shield <= 0 then
            unveil()
            sound("shield-break", { at = u.at, volume = 0.6 })
        end
    end
    u.health -= much
    u.hurt = time()
    if h.slow then now_slow, slow_until = h.slow[1], time() + h.slow[2] end
    if h.stun then stun_until = math.max(stun_until, time() + h.stun) end
    local push = h.push
    if h.pull and h.from then
        local to = flat(h.from - u.at)
        push = unit(to) * math.min(h.pull, vector.magnitude(to) - 1.5) * 2.6 + vec(0, 4, 0)
    end
    if push then
        if steered then player.velocity = push + vec(0, 1, 0) else body:shove(if A.on then vec(push.x, math.min(push.y, 2.5), push.z) else push) end
    end
    if much > 14 and u.health > 0 and time() > flinched + 0.7 and time() - last_shot > 0.3 then
        flinched = time()
        gesture("Flinch")
    end
    if you and much > 4 then
        if steered then camera.shake(math.clamp(much / 120, 0.08, 0.5)) end
        sound("punch", { volume = math.clamp(much / 60, 0.2, 0.8), pitch = 0.9 })
    end
    if u.health <= 0 then down(h) end
end)
on("heal", function(h)
    if type(h) ~= "table" or h.object ~= self.id or u.hidden then return end
    u.health = math.min(u.max, u.health + h.amount)
    if not h.quiet then burst(chest(), { count = 6, speed = 1.5, size = 0.05, color = "#9dff9a" }) end
end)
on("ward", function(w)
    if w.object ~= self.id or u.hidden then return end
    u.shield, u.shield_until, u.shield_max = w.amount, time() + w.seconds, w.amount
    unveil()
    local mine = effect("ward", body, { color = w.color })
    trail = mine
    after(w.seconds, function()
        if trail == mine then unveil() end
    end)
end)
on("earn", function(e)
    if e.object ~= self.id then return end
    u.money += e.amount
    u.total += e.amount
    u.xp += e.xp or 0
    local n = if A.on then math.min(level_from(u.xp), 18) else level_from(u.total)
    if n > u.level then
        local more = (n - u.level) * (set.health_level or 38)
        u.points += n - u.level
        u.max_mana += (n - u.level) * (set.mana_level or 45)
        u.level = n
        u.max += more
        if not u.hidden then u.health += more end
        if you then
            effect("level-gain", if steered then player else body)
            send("say", { words = `Level {n}`, seconds = 1.6 })
        end
    end
end)
on("boon", function(b)
    if b.object ~= self.id then return end
    boon, boon_until = b.kind, time() + b.seconds
    if b.kind == "mending" then u.health = math.min(u.max, u.health + u.max * 0.3) end
    if you then send("say", { words = b.words, seconds = 2 }) end
end)
on("match_over", function()
    still = true
    body:stop_walking()
    if steered then player.enabled = false end
end)

-- THE PLAYER
local shown, said = {}, 0
local function show(name, v)
    if shown[name] ~= v then
        shown[name] = v
        menu.set(name, v)
    end
end
local function display()
    show("health", math.max(0, math.ceil(u.health)))
    show("max_health", math.ceil(u.max))
    show("shield", if time() < u.shield_until then math.ceil(u.shield) else 0)
    show("shield_max", math.ceil(u.shield_max or 100))
    show("level", u.level)
    show("money", math.floor(u.money))
    local a, b = if u.level == 1 then 0 else needed(u.level - 1), needed(u.level)
    show("next_level", math.floor(math.clamp(((if A.on then u.xp else u.total) - a) / (b - a), 0, 1) * 40) / 40)
    show("rounds", if time() < reload_until then 0 else clip)
    show("reloading", time() < reload_until)
    if steered then
        show("stamina", math.floor(player.stamina * 20) / 20)
        show("max_stamina", player.max_stamina)
    end
    local rows, same = {}, {}
    for i, a in abilities do
        local wait = math.max(0, u.ready[i] - time())
        local long = a.cooldown * math.max(0.4, 1 - gives("haste"))
        local open = if A.on then u.ranks[i] > 0 else u.level >= a.level
        rows[i] = {
            icon = a.icon, name = a.name, key = input.label(`ability_{i}`), part = if open then math.ceil(wait / long * 30) / 30 else 0,
            left = if not open then (if A.on then "" else `Lv {a.level}`) elseif wait > 0 then tostring(math.ceil(wait)) else "", ready = open and wait <= 0, shut = not open or wait > 0,
        }
        if A.on then
            rows[i].learn, rows[i].cost, rows[i].about = A.can_learn(i), a.cost, a.about
            rows[i].rank = string.rep("•", u.ranks[i])
            rows[i].dry = open and u.mana < a.cost
            rows[i].ready = rows[i].ready and not rows[i].dry
            rows[i].shut = not rows[i].ready
        end
        same[i] = `{rows[i].part}{rows[i].left}{rows[i].key}{rows[i].learn}{rows[i].rank}{rows[i].dry}`
    end
    local key = table.concat(same, "|")
    if shown.abilities ~= key then
        shown.abilities = key
        menu.set("abilities", rows)
    end
    -- Whoever the player fights with.
    local o = u.seen_hit and all[u.seen_hit]
    if o and o ~= u and (o.hurt or -9) > (if o.kind == "troop" then lanes().time else time()) - 3 and (o.health or 0) > 0 then
        show("foe", if o.kind == "troop" then "" else o.name or "")
        show("foe_part", math.ceil(o.health / o.max * 60) / 60)
    else
        show("foe", "")
    end
    show("back_in", if u.hidden then math.ceil(u.back_at - time()) else 0)
    show("dealt", if time() - (u.dealt_at or -9) < 0.9 then math.floor((u.dealt or 0) + 0.5) else 0)
    show("boon", if time() < boon_until then boon else "")
    if A.on then A.display() end
end

-- What the middle of the view is on: a place, and the way there from the chest.
local function aim()
    local eye, way = camera.position, camera.direction
    local from = eye + way * math.max(0, vector.dot(chest() - eye, way))
    local to = from + way * 80
    local hit = raycast(from + way * 0.3, way, 80)
    if hit then to = hit.position end
    -- Troops can be walked through, so a look finds them by where they are.
    local best, near = nil, 80
    for _, o in all do
        if o.team ~= team and not o.hidden and (o.health or 1) > 0 then
            local at = place(o) + vec(0, (o.tall or 1.7) * 0.5, 0)
            local along = vector.dot(at - from, way)
            if along > 0.5 and along < near then
                local off = at - from - way * along
                if vector.magnitude(flat(off)) < (o.wide or 0.5) + 0.12 and math.abs(off.y) < (o.tall or 1.7) * 0.55 then best, near = from + way * along, along end
            end
        end
    end
    if best and vector.magnitude(best - from) < vector.magnitude(to - from) then to = best end
    return to, unit(to - chest())
end
-- A place on the ground that an ability can reach.
local function ground(a, to)
    local way = to - u.at
    local long = vector.magnitude(flat(way))
    if long > a.range then to = u.at + way * (a.range / long) end
    local hit = raycast(to + vec(0, 0.5, 0) - unit(way) * 0.3, vec(0, -1, 0), 40)
    return if hit then hit.position else vec(to.x, u.at.y, to.z)
end

local function steer()
    u.at = player.position
    if u.hidden or not player.enabled then return end
    if time() < stun_until then
        player.pace = 0
        player.strafes = false
        return
    end
    player.pace = (1 + gives("speed")) * (if boon == "haste" and time() < boon_until then 1.3 else 1) * (if time() < slow_until then 1 - now_slow else 1)
    local way, to = nil, nil
    if input.down("primary") and time() >= shot_at and time() >= reload_until then
        to, way = aim()
        fire(way)
    elseif clip < SHOT.clip and time() - last_shot > 2.2 then
        clip = SHOT.clip
    end
    if input.pressed("r") and clip < SHOT.clip and time() >= reload_until then
        clip, reload_until = SHOT.clip, time() + SHOT.reload
        sound("switch", { volume = 0.5 })
    end
    for i, a in abilities do
        if input.pressed(`ability_{i}`) then
            if not way then to, way = aim() end
            if a.does == "dash" and vector.magnitude(flat(player.velocity)) > 2 then way = unit(flat(player.velocity)) end
            if cast(i, way, ground(a, to)) then
                last_shot = math.max(last_shot, time() - 0.3)
            else
                sound("cancel", { volume = 0.4 })
            end
        end
    end
    -- The body looks where the shots go, and the legs step to the side.
    local aiming = time() - last_shot < 0.75 or input.down("primary")
    player.strafes = aiming
    if aiming and arms then
        body:aim(camera.direction)
        aim_until = time() + 0.3
    end
end

-- SEEN FROM ABOVE
function A.reach() return SHOT.range * (1 + gives("range")) end
function A.pace() return (set.speed or A.speed) * (1 + gives("speed")) * (if boon == "haste" and time() < boon_until then 1.3 else 1) * (if time() < slow_until then 1 - now_slow else 1) end
function A.rest() return SHOT.rest / (1 + gives("quick")) end
function A.go(to, near) body:walk_to(to, { speed = A.pace(), near = near or 0.12, soon = true }) end
function A.can_learn(n)
    local a = abilities[n]
    if not a or u.points < 1 then return false end
    if n == 4 then return u.ranks[4] < 3 and u.level >= a.level + 5 * u.ranks[4] end
    return u.ranks[n] < 5 and u.ranks[n] < math.ceil(u.level / 2)
end
function A.learn(n)
    if not A.can_learn(n) then return false end
    u.points -= 1
    u.ranks[n] += 1
    return true
end
function A.strike(id)
    local o = all[id]
    shot_at, last_shot = time() + A.rest(), time()
    A.swing += 1
    local mine, quick = A.swing, math.min(A.rest(), 1)
    local wait = 0.24 * quick
    body:stop_walking()
    body:watch(place(o))
    gesture(if own and hand == -1 then "ShootLeft" else "ShootRight", nil, if own then 1 else 0.55 / quick)
    hand = -hand
    if o.kind == "champion" then u.fights_until, u.attacks_until = time() + 3, time() + 1.5 end
    after(wait, function()
        -- Whoever walks on before the blow falls hits nobody.
        if A.swing ~= mine or u.hidden or not all[id] or (all[id].health or 1) <= 0 then return end
        local much = SHOT.damage * (1 + 0.05 * (u.level - 1)) * (1 + gives("damage")) * (if boon == "power" and time() < boon_until then 1.25 else 1) * (if you then 1 else 0.8 + skill * 0.2)
        local way = unit(flat(place(o) - u.at))
        if SHOT.range <= 3 then
            shoot{ unseen = true, at = place(o) + vec(0, 0.9, 0), from = u.at, way = way, to = id, speed = 0, left = 0, damage = much, color = color, big = true, towers = 0.9 }
            sound("punch", { at = u.at, volume = if you then 0.5 else 0.25, pitch = 1.1 + math.random() * 0.15 })
        else
            shoot{ at = palm(way, 1), way = way, to = id, speed = math.min(SHOT.speed, 24), left = 60, damage = much, size = math.max(SHOT.size, 0.2), color = color, big = true, towers = 0.9 }
            sound("whoosh", { at = u.at, pitch = 1.7 + math.random() * 0.2, volume = if you then 0.5 else 0.25 })
        end
    end)
end
-- Who stands nearest, and can be fought.
function A.nearest(far_off, wild)
    local best, most = nil, far_off
    for id, o in all do
        if o.team ~= team and not o.hidden and not o.unseen and (o.health or 1) > 0 and (wild or o.kind ~= "camp" and o.kind ~= "giant") then
            local gap = far(place(o), u.at) - (o.wide or 0.5)
            if gap < most then best, most = id, gap end
        end
    end
    return best
end
function A.fight(id)
    local o = all[id]
    if not o or o.hidden or o.unseen or (o.health or 1) <= 0 then return false end
    local reach = A.reach() + (o.wide or 0.5)
    if far(place(o), u.at) <= reach then
        if time() >= shot_at then
            A.strike(id)
        elseif time() > last_shot + 0.3 then
            body:stop_walking()
            body:watch(place(o))
        end
    elseif time() > last_shot + 0.24 then
        body:watch()
        A.go(place(o), reach - 0.25)
    end
    return true
end
function A.obey()
    A.next = time() + 0.05
    u.reach = A.reach()
    u.strikes = SHOT.damage * (1 + 0.05 * (u.level - 1)) * (1 + gives("damage"))
    if time() < stun_until then
        A.swing += 1
        return body:stop_walking()
    end
    if time() < A.look_until then return end
    local o = A.order
    if o.kind == "move" then
        A.target = nil
        body:watch()
        if far(o.to, u.at) < 0.3 or o.since and time() > o.since and body.walking ~= "walking" then
            A.order = { kind = "stop" }
        else
            A.go(o.to)
            -- It takes a moment until the walking begins.
            o.since = o.since or time() + 0.4
        end
    elseif o.kind == "attack" then
        if not A.fight(o.target) then A.order = { kind = "stop" } end
    elseif o.kind == "attack_move" then
        if time() > (A.looked or 0) or not A.target then
            A.looked = time() + 0.25
            A.target = A.nearest(A.reach() + 2.5, false)
        end
        if not A.target or not A.fight(A.target) then
            A.target = nil
            body:watch()
            if far(o.to, u.at) < 0.4 then A.order = { kind = "stop" } else A.go(o.to) end
        end
    elseif o.kind == "recall" then
        body:stop_walking()
        if (u.hurt or -9) > o.since then
            A.order = { kind = "stop" }
        elseif time() > o.since + 4 then
            effect("teleport", u.at, { color = color })
            body:move_to(home + vec(0, body.size.y * 0.5, 0))
            effect("teleport", home, { color = color })
            A.order = { kind = "stop" }
        end
    else
        -- Whoever stands around defends the place.
        if A.target and not A.fight(A.target) then A.target = nil end
        if not A.target and time() > (A.looked or 0) then
            A.looked = time() + 0.25
            A.target = A.nearest(A.reach(), false)
            if not A.target then
                body:stop_walking()
                body:watch()
            end
        end
    end
end
function A.take(o)
    if u.hidden or still then return end
    if o.kind == "cast" then
        local a = abilities[o.n]
        if not a or not o.to then return end
        local way = unit(flat(o.to - u.at))
        if cast(o.n, way, ground(a, o.to)) then
            A.swing += 1
            if a.does ~= "shield" and a.does ~= "heal" then
                body:stop_walking()
                body:watch(u.at + way * 3)
                A.look_until = math.max(A.look_until, time() + 0.22)
            end
            if A.order.kind == "recall" then A.order = { kind = "stop" } end
        elseif you then
            sound("cancel", { volume = 0.4 })
        end
        return
    end
    -- The same again must not stop a blow that is on its way.
    if o.kind == "attack" and A.order.kind == "attack" and A.order.target == o.target then return end
    if o.kind == "recall" then
        if A.order.kind == "recall" or far(u.at, home) < 6 then return end
        o.since = time()
        -- The circle is there as long as it stands in it.
        local circle = effect("magic-circle", u.at, { size = 1, color = color })
        local function look()
            if A.order == o and not u.hidden then after(0.1, look) else circle:stop() end
        end
        after(0.1, look)
        if you then sound("magic-charge", { volume = 0.5 }) end
    end
    A.swing += if o.kind == "move" or o.kind == "stop" then 1 else 0
    A.order, A.target, A.looked = o, nil, 0
    A.obey()
end
function A.display()
    show("mana", math.floor(u.mana))
    show("max_mana", math.floor(u.max_mana))
    show("points", u.points)
    show("last_hits", u.last_hits or 0)
    show("kills", u.kills)
    show("deaths", u.deaths)
    show("helped", u.helped)
    show("recall", if A.order.kind == "recall" then math.clamp(math.floor((time() - A.order.since) * 10) / 40, 0, 1) else 0)
    if A.items ~= #u.items then
        A.items = #u.items
        menu.set("items", u.item_rows or {})
    end
end
function A.begin()
    A.on = true
    u.reach = A.reach()
    -- What was made for the street is brought down to what can be seen from above.
    if not (set.attack and set.attack.range) then SHOT.range = 6 end
    if not (set.attack and set.attack.rest) then SHOT.rest, SHOT.damage = 1, math.max(SHOT.damage, 24) end
    for i, a in abilities do
        a.cost = a.cost or (if i == 4 then 100 else 50)
        if a.does == "bolt" or a.does == "pull" or a.does == "blast" or a.does == "zone" then a.range = math.min(a.range, 12) end
        if a.does == "dash" then a.range = math.min(a.range, 6) end
        if a.radius then a.radius = math.min(a.radius, 7) end
    end
    u.reach, u.home, u.skill, u.lane, u.role, u.pace = SHOT.range, home, skill, set.lane or 1, set.role, set.speed or A.speed
    on("order", function(o) if o.object == self.id then A.take(o) end end)
    on("learn", function(l)
        if l.object == self.id and A.learn(l.n) and you then sound("power_up", { volume = 0.4, pitch = 1.4 }) end
    end)
end

-- THE COMPUTER
local lane, lane_until = set.lane or 1, 0
local mode, aimed, best, seen_at = "lane", nil, nil, 0
local side, side_until = 0, 0
local goal, last_goal, before = nil, nil, {}
local function spot(l, s, off)
    local parts = l.parts
    local p = parts[#parts]
    for _, q in parts do
        if s < q.from + q.long then p = q break end
    end
    return p.a + p.ahead * (s - p.from) + p.side * off
end
local function along(l, at)
    local most, s = math.huge, 0
    for _, p in l.parts do
        local to = at - p.a
        local t = math.clamp(vector.dot(to, p.ahead), 0, p.long)
        local off = vector.magnitude(to - p.ahead * t)
        if off < most then most, s = off, p.from + t end
    end
    return s, most
end

local function pick_lane(M)
    lane_until = time() + 35 + math.random() * 30
    if M.time < 150 and set.lane then return end
    -- Where the other side is close to the own base help is needed, and where friends are it is wanted.
    local score = {}
    for i, l in M.ways do
        score[i] = math.random() * 0.5
        for _, t in M.troops do
            if t.lane == i and t.team ~= team then
                local left = if team == "player" then t.s / l.length else 1 - t.s / l.length
                if left < 0.4 then score[i] += 0.08 end
            end
        end
        if i == lane then score[i] += 0.2 end
    end
    for i, s in score do
        if s > score[lane] then lane = i end
    end
end

local function think()
    if u.hidden or still then return end
    u.at = body.feet
    local M = lanes()
    if not M or not M.ways or #M.ways == 0 then return end
    if lane > #M.ways then lane = 1 end
    if time() > lane_until then pick_lane(M) end
    local l = M.ways[lane]
    local dir = if team == "player" then 1 else -1
    local part = u.health / u.max
    if mode ~= "home" and part < 0.24 - skill * 0.05 then
        mode = "home"
    elseif mode == "home" and part > 0.9 then
        mode = "lane"
    end

    -- Whom to shoot at: champions if it can be won, troops that are nearly done, towers with company.
    local near = {}
    for id, o in all do
        if o.team ~= team and not o.hidden and (o.health or 1) > 0 then
            local gap = far(place(o), u.at)
            if gap < SHOT.range then
                local score = gap * 0.6
                if o.kind == "champion" then
                    score -= 10 + 14 * (1 - o.health / o.max) * skill
                elseif o.kind == "troop" then
                    if o.health < SHOT.damage * 3 then score -= 7 end
                elseif o.kind == "camp" or o.kind == "giant" then
                    score += 100
                elseif o.kind == "tower" or o.kind == "core" then
                    score += 4
                end
                if id == aimed then score -= 3 end
                if score < 60 then table.insert(near, { id = id, o = o, score = score, gap = gap }) end
            end
        end
    end
    table.sort(near, function(a, b) return a.score < b.score end)
    best = nil
    for i = 1, math.min(#near, 3) do
        local o = near[i].o
        if clear(chest(), place(o) + vec(0, (o.tall or 1.7) * (o.aim or 0.6), 0)) then
            best = near[i]
            break
        end
    end
    if best and best.id ~= aimed then seen_at = time() + 0.55 - 0.4 * skill end
    aimed = best and best.id

    -- Where to stand: a little behind the first of the own troops, and out of reach of towers that have nobody else to shoot at.
    local mine = along(l, u.at)
    local front = nil
    for _, t in M.troops do
        if t.lane == lane and t.team == team and not t.done then
            local s = t.s * dir
            if not front or s > front then front = s end
        end
    end
    local want
    if front then
        want = front * dir - dir * (4 + 3 * (1 - skill))
    else
        want = if dir == 1 then l.length * 0.3 else l.length * 0.7
    end
    local company = 0
    for _, o in all do
        if (o.kind == "tower" or o.kind == "core") and o.team ~= team and (o.health or 0) > 0 then
            local s, off = along(l, o.at)
            if off < 16 then
                company = 0
                for _, t in M.troops do
                    if t.team == team and t.lane == lane and math.abs(t.s - s) < 17 then company += 1 end
                end
                -- With company near enough to shoot at it, alone never under it.
                local keep = if company >= 2 then 13 else 22
                if dir == 1 then want = math.min(want, s - keep) else want = math.max(want, s + keep) end
            end
        end
    end
    if best and best.o.kind == "champion" and part > 0.45 and best.o.health < u.health * 1.1 then
        -- Goes after somebody weaker, but not for long and not too far.
        local s = along(l, place(best.o))
        want = if dir == 1 then math.min(want + 9, s - 8) else math.max(want - 9, s + 8)
    end
    if time() > side_until then
        side = (math.random() - 0.5) * 2 * 4.6
        side_until = time() + 0.9 + math.random() * 1.3
    end

    if mode == "home" then
        goal = home
        for i, a in abilities do
            if (a.does == "shield" or a.does == "heal") and time() - (u.hurt or -9) < 1.5 then cast(i, vec(0, 0, 1), u.at) end
            if a.does == "dash" and time() - (u.hurt or -9) < 1 and part < 0.2 then cast(i, unit(flat(home - u.at)), u.at) end
        end
        if far(u.at, home) < 2 then goal = nil end
    else
        -- In steps along the lane, so that the way there is always short.
        local next = mine + math.clamp(want - mine, -14, 14)
        goal = spot(l, math.clamp(next, 2, l.length - 2), side)
        if best and best.o.kind == "champion" then
            for i, a in abilities do
                if time() > seen_at + 0.3 and math.random() < 0.12 + skill * 0.3 then
                    local o, gap = best.o, best.gap
                    local to = place(o)
                    local way = unit(to + vec(0, 1, 0) - chest())
                    local good = false
                    if a.does == "bolt" or a.does == "pull" or a.does == "blast" or a.does == "zone" then
                        good = gap < a.range * 0.9
                    elseif a.does == "dash" then
                        good = gap < a.range and o.health < u.health and part > 0.5
                    elseif a.does == "shield" or a.does == "heal" then
                        good = part < 0.65
                    end
                    if good and cast(i, way, to) then break end
                end
            end
        elseif best and best.o.kind == "troop" and part > 0.5 then
            -- Into the middle of a crowd.
            for i, a in abilities do
                if a.radius and (a.does == "bolt" or a.does == "blast" or a.does == "zone") and i < 4 and best.gap < a.range * 0.9 and math.random() < 0.05 then
                    local to = place(best.o)
                    cast(i, unit(to + vec(0, 0.6, 0) - chest()), to)
                    break
                end
            end
        end
    end
    local speed = (set.speed or 6) * (1 + gives("speed")) * (if boon == "haste" and time() < boon_until then 1.3 else 1) * (if time() < slow_until then 1 - now_slow else 1)
    if time() < stun_until then
        body:stop_walking()
    elseif goal and far(goal, u.at) > 0.8 then
        body:walk_to(goal, { speed = if best and mode == "lane" then speed * 0.62 else speed, near = 0.6 })
    end
    if best then body:watch(place(best.o) + vec(0, 1, 0)) else body:watch() end
end

local function shoot_at()
    if not best or mode == "home" and math.random() > 0.3 or time() < seen_at or time() < stun_until then return end
    local o = all[best.id]
    if not o or o.hidden or (o.health or 1) <= 0 or time() < shot_at or time() < reload_until then return end
    local at = place(o) + vec(0, (o.tall or 1.7) * (o.aim or 0.6), 0)
    local from = chest()
    local long = vector.magnitude(at - from)
    -- The good ones aim at where somebody is going to be, and all of them miss sometimes.
    local old = before[best.id]
    if old and o.kind == "champion" then at += (place(o) - old.at) / math.max(time() - old.time, 0.01) * (long / SHOT.speed) * skill end
    local off = long * (0.055 - 0.04 * skill)
    at += vec((math.random() - 0.5) * 2 * off, (math.random() - 0.5) * off, (math.random() - 0.5) * 2 * off)
    if fire(unit(at - from)) then shot_at += SHOT.rest * (1 - skill) * math.random() end
end

function start()
    if lanes() and lanes().view == "above" then A.begin() end
    if lanes() == nil then print("champion: the scene has no object with the script lanes, so nothing can be shot") end
    if you then
        if steered then turned = player.yaw end
        player.data.safe_until = nil
        menu.show(if A.on then "hud-above" else "hud-champion", { hero = u.name, abilities = {}, health = u.health, max_health = u.max, shield = 0, level = 1, money = 0, next_level = 0, rounds = SHOT.clip, clip = SHOT.clip, say = "", hint = "", foe = "", back_in = 0, boon = "", reloading = false })
        every(0.06, display)
    elseif not A.on then
        after(self.id % 12 / 60, function()
            every(0.2, think)
            every(0.5, function()
                for id, o in all do
                    if o.kind == "champion" and o.team ~= team then before[id] = { at = place(o), time = time() } end
                end
            end)
        end)
    end
    -- Health comes back slowly, and quickly at home.
    every(0.25, function()
        if u.hidden or still then return end
        local more = regen + gives("regen") + u.level * 0.3
        if boon == "mending" and time() < boon_until then more += u.max * 0.02 end
        if far(u.at, home) < (if A.on then 7 else 13) then
            more += u.max * 0.12
            u.mana = math.min(u.max_mana, u.mana + u.max_mana * 0.03)
        end
        u.mana = math.min(u.max_mana, u.mana + (2.4 + u.level * 0.25 + gives("flow")) * 0.25)
        u.health = math.min(u.max, u.health + more * 0.25)
    end)
end

if you then
    on("say", function(what)
        said += 1
        local mine = said
        menu.set("say", what.words)
        after(what.seconds or 2, function()
            if said == mine then menu.set("say", "") end
        end)
    end)
    on("hint", function(h) menu.set("hint", h.words or "") end)
    on("cutscene_end", function() if steered and (u.hidden or still) then player.enabled = false end end)
    -- Scripts for enemies hurt the player with this.
    on("hurt", function(from) send("hit", { object = self.id, damage = 30, from = from, by = "wild" }) end)
end

function update(dt)
    if still then return end
    if aim_until > 0 and time() > aim_until then
        body:aim()
        aim_until = 0
    end
    if u.hidden then
        if time() >= u.back_at then back() end
        return
    end
    if A.on then
        u.at = body.feet
        if time() >= A.next then A.obey() end
    elseif you then
        steer()
        -- Whoever falls off the map starts again at home.
        if u.at.y < home.y - 30 then down{ from = u.at } end
    else
        u.at = body.feet
        shoot_at()
    end
end

function saving()
    return { entry = u, order = A.order, clip = clip, lane = lane, mode = mode, boon = boon, boon_until = boon_until, still = still }
end
function loaded(s)
    field = player.data.field
    all = field.all
    if not s then return end
    for k, v in s.entry do u[k] = v end
    u.who = body
    all[self.id] = u
    clip, lane, mode, boon, boon_until, still = s.clip, s.lane, s.mode, s.boon, s.boon_until, s.still
    if u.hidden then u.back_at = time() + 1 end
    abilities = u.abilities or abilities
    A.order, A.items = s.order or A.order, nil
    shown = {}
end
