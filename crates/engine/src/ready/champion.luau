-- A champion for games with lanes: shots, four abilities, levels, money, falling and coming back. The same script for the player and for those that the computer plays.
-- Put it on a figure that can walk. If that is the player's `body`, the player plays it, otherwise it finds its own way, fights, retreats and buys. Needs the script lanes.
-- Settings in data: team ("player" or "enemy"), name, lane (where the computer starts), skill (0 easy to 1 hard, 0.5), health (560), regen (3), speed (6, for the computer),
-- attack {damage = 12, rest = 0.2, clip = 20, reload = 1.7, range = 42, speed = 70, size = 0.13, color}, and abilities, a list of up to four:
-- {name, icon, about, does, damage, cooldown, range, radius, seconds, level, color, effect, animation, slow, stun, wait, speed}. level: from which level it can be used (5 for the fourth).
-- does: bolt (flies ahead, bursts with a radius), blast (strikes the ground at a place after wait), zone (a place that hurts for some seconds), dash (rushes ahead and hurts on the way),
-- shield (takes damage for some seconds, for friends nearby too with a radius), heal (the same with health), pull (drags somebody near).
-- Keys: the actions primary, ability_1 to ability_4 and market. Other scripts can send("hit", ..), send("heal", {object, amount}) and send("earn", {object, amount}).
local set = self.data
local body = self
local function is_you() return player.body ~= nil and player.body.id == body.id end
local you = is_you()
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
if you then home = player.position end
local u = {
    who = body, kind = "champion", team = team, name = set.name or body.name, you = you or nil, at = home, tall = body.tall, wide = 0.45, aim = 0.62,
    max = set.health or 560, money = set.money or 0, total = 0, level = 1, items = {}, gives = {}, kills = 0, deaths = 0, helped = 0,
    ready = { 0, 0, 0, 0 }, shield = 0, shield_until = 0, back_at = 0,
}
u.health = u.max
all[self.id] = u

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
    if not a or u.hidden or u.level < a.level or time() < u.ready[n] or time() < stun_until then return false end
    u.ready[n] = time() + a.cooldown * math.max(0.4, 1 - gives("haste"))
    local much = a.damage * power() * (if you then 1 else 0.6 + skill * 0.4)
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
            u.at = if you then player.position else body.feet
            shoot{ at = palm(way, 1), way = way, speed = a.speed or 36, left = a.range, damage = much, radius = a.radius, size = a.size or 0.34, color = a.color, effect = a.effect, slow = slow, stun = a.stun, pull = if kind == "pull" then a.pull or 12 else nil, width = 0.35, big = true, towers = 0.5 }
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
        if you then
            player.velocity = go * (a.range / seconds) * 0.75 + vec(0, 3.2, 0)
        else
            body:stop_walking()
            body:shove(go * a.range * 3.4)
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
    if not you then body:stop_walking() end
    if not pcall(function() body:fall(push) end) then play({ "defeat", "death", "die", "fall" }, { hold = true }) end
    if you then
        player.enabled = false
        player.velocity = vec(0, 0, 0)
        sound("lose", { volume = 0.5 })
        camera.shake(0.6)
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
    u.hidden, u.health, u.at = false, u.max, home
    now_slow, stun_until = 0, 0
    clip, reload_until = SHOT.clip, 0
    body:rest()
    if body.fallen then body:get_up() end
    body.visible, body.solid = true, not you
    if you then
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
        by.fights_until = time() + 3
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
        if you then player.velocity = push + vec(0, 1, 0) else body:shove(push) end
    end
    if much > 14 and u.health > 0 and time() > flinched + 0.7 and time() - last_shot > 0.3 then
        flinched = time()
        gesture("Flinch")
    end
    if you and much > 4 then
        camera.shake(math.clamp(much / 120, 0.08, 0.5))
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
    local n = level_from(u.total)
    if n > u.level then
        local more = (n - u.level) * (set.health_level or 38)
        u.level = n
        u.max += more
        if not u.hidden then u.health += more end
        if you then
            effect("level-gain", player)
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
    if you then player.enabled = false end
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
    show("next_level", math.floor((u.total - a) / (b - a) * 40) / 40)
    show("rounds", if time() < reload_until then 0 else clip)
    show("reloading", time() < reload_until)
    show("stamina", math.floor(player.stamina * 20) / 20)
    show("max_stamina", player.max_stamina)
    local rows, same = {}, {}
    for i, a in abilities do
        local wait = math.max(0, u.ready[i] - time())
        local long = a.cooldown * math.max(0.4, 1 - gives("haste"))
        local open = u.level >= a.level
        rows[i] = {
            icon = a.icon, name = a.name, key = input.label(`ability_{i}`), part = if open then math.ceil(wait / long * 30) / 30 else 0,
            left = if not open then `Lv {a.level}` elseif wait > 0 then tostring(math.ceil(wait)) else "", ready = open and wait <= 0, shut = not open or wait > 0,
        }
        same[i] = `{rows[i].part}{rows[i].left}{rows[i].key}`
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
    if lanes() == nil then print("champion: the scene has no object with the script lanes, so nothing can be shot") end
    if you then
        turned = player.yaw
        player.data.safe_until = nil
        menu.show("hud-champion", { hero = u.name, abilities = {}, health = u.health, max_health = u.max, shield = 0, level = 1, money = 0, next_level = 0, rounds = SHOT.clip, clip = SHOT.clip, say = "", hint = "", foe = "", back_in = 0, boon = "", reloading = false })
        every(0.06, display)
    else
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
        if far(u.at, home) < 13 then more += u.max * 0.12 end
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
    on("cutscene_end", function() if u.hidden or still then player.enabled = false end end)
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
    if you then
        steer()
        -- Whoever falls off the map starts again at home.
        if u.at.y < home.y - 30 then down{ from = u.at } end
    else
        u.at = body.feet
        shoot_at()
    end
end

function saving()
    return { entry = u, clip = clip, lane = lane, mode = mode, boon = boon, boon_until = boon_until, still = still }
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
    shown = {}
end
