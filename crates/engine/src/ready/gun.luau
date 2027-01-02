-- Lets the player hold and fire weapons in first person: aim, fire, reload, and change between several. The op "weapons" in change_scene puts it in with its parts.
-- Keys: primary fires, secondary aims, r or pad_x reloads, f or pad_up looks at it, q or pad_y takes the next one, and 1 to 9 pick one.
-- Settings in data: weapons (made by the op; each may change damage, rate, rounds, reload, kick, spread, pellets, auto, reach, zoom), skin, charm, reload_key, next_key, look_key, endless (true: never runs out), spare (magazines for each, 5), banner (badges NAME-1 to NAME-5, NAME-last and NAME-head for knocking somebody out, or "none"; a skin brings its own), banner_seconds (how long a row of them may take, 10), voice (who speaks, a file in voices).
-- Whoever is hit is told by send("hit", {object, damage, position, head, by = "player"}), which the scripts enemy and target understand. send("weapon", "rifle") gives one into the hands, send("weapon", "") takes it away.
local set = self.data
-- Each has its own feel. rate is shots a second, reload in seconds, kick and spread in degrees, zoom is how much closer it looks when aiming.
local KINDS = {
    ["pistol"] = { damage = 24, rate = 7, rounds = 14, reload = 1.4, kick = 0.9, spread = 0.5, zoom = 1.15, sound = "shot-pistol" },
    ["heavy-pistol"] = { damage = 58, rate = 2.4, rounds = 6, reload = 2.1, kick = 3.2, spread = 0.35, zoom = 1.25, sound = "shot-heavy" },
    ["machine-pistol"] = { damage = 17, rate = 14, rounds = 24, reload = 1.6, kick = 0.7, spread = 1.3, zoom = 1.15, auto = true, sound = "shot-smg" },
    ["smg"] = { damage = 20, rate = 12.5, rounds = 32, reload = 1.9, kick = 0.55, spread = 0.9, zoom = 1.2, auto = true, sound = "shot-smg" },
    ["shotgun"] = { damage = 11, rate = 1.25, rounds = 7, reload = 2.6, kick = 4.2, spread = 2.9, pellets = 10, reach = 45, zoom = 1.1, sound = "shot-shotgun", pump = true },
    ["carbine"] = { damage = 27, rate = 10, rounds = 28, reload = 2.0, kick = 0.65, spread = 0.45, zoom = 1.3, auto = true, sound = "shot-rifle" },
    ["rifle"] = { damage = 34, rate = 9, rounds = 30, reload = 2.3, kick = 0.85, spread = 0.4, zoom = 1.35, auto = true, sound = "shot-rifle" },
    ["marksman-rifle"] = { damage = 62, rate = 4, rounds = 12, reload = 2.4, kick = 2.2, spread = 0.9, zoom = 3, scope = true, sound = "shot-marksman" },
    ["sniper-rifle"] = { damage = 140, rate = 0.8, rounds = 5, reload = 3.1, kick = 5, spread = 3, zoom = 5, scope = true, sound = "shot-sniper", pump = true },
    ["machine-gun"] = { damage = 30, rate = 11, rounds = 90, reload = 4.2, kick = 0.8, spread = 1.1, zoom = 1.2, auto = true, sound = "shot-machine" },
    ["knife"] = { damage = 55, rate = 2, reach = 2.1, blade = true, sound = "knife-swing" },
    ["claw-knife"] = { damage = 42, rate = 3, reach = 1.8, blade = true, sound = "knife-swing" },
    ["fold-knife"] = { damage = 48, rate = 2.4, reach = 2.0, blade = true, sound = "knife-swing" },
    ["short-sword"] = { damage = 75, rate = 1.5, reach = 2.9, blade = true, sound = "knife-swing" },
    ["hatchet"] = { damage = 90, rate = 1.2, reach = 2.4, blade = true, sound = "knife-swing" },
}
local reload_key, next_key, look_key = set.reload_key or "r", set.next_key or "q", set.look_key or "f"
local PARTS = { "body", "magazine", "action", "hands", "left", "arm", "left-arm" }
-- What is the player's own, and not the weapon's.
local MINE = { hands = true, left = true, arm = true, ["left-arm"] = true }
local list, number, now = {}, 0, nil
local fired_at, next_at, reload_from, drawn_at = -10, 0, nil, -10
local aim, kick, turn, pull, sway, heat = 0, 0, 0, 0, vec(0, 0, 0), 0
local last_struck = nil
local steps, usual_fov, last_yaw, last_pitch, last_shot = {}, nil, nil, nil, {}
local hidden = false
menu.show("hud-gun", { weapon = "", rounds = 0, spare = 0, aiming = false, scope = false, mark = 0 })

local function v3(a) return if a then vec(a[1], a[2], a[3]) else nil end
-- The directions in which there is room for an arm: the middle of them and the cosine of how far it may be from that.
local function cone(a) return if type(a) == "table" then { way = v3(a.way), cos = a.cos } else nil end
local function soft(t) return t * t * (3 - 2 * t) end
local function ease(from, to, rate, dt) return from + (to - from) * (1 - math.exp(-rate * dt)) end

-- Poses of a hand, as lists of how each bone is turned.
local function bones(all)
    local out = {}
    for name, pose in all or {} do
        out[name] = {}
        for bone, turn in pose do out[name][bone] = v3(turn) end
    end
    return out
end
local POSES = { right = bones(set.poses and set.poses.right), left = bones(set.poses and set.poses.left) }

for _, w in set.weapons or {} do
    local k = table.clone(KINDS[w.name] or KINDS.rifle)
    for name, value in w do
        if name ~= "parts" and name ~= "points" then k[name] = value end
    end
    k.parts, k.at, k.centre = {}, {}, {}
    k.sidearm = w.name == "pistol" or w.name == "heavy-pistol" or w.name == "machine-pistol"
    for _, p in PARTS do
        local one = w.parts and w.parts[p]
        local o = one and get(one.id)
        if o then
            k.parts[p], k.centre[p] = o, v3(one.centre)
            o.visible = false
        end
    end
    for name, value in w.points or {} do k.at[name] = v3(value) end
    -- What its skin adds and does. Lists come from a file, so their first entry may be far from the first moment.
    k.pieces, k.show = {}, w.show or { moments = {}, effects = {} }
    for _, p in w.pieces or {} do
        local o = get(p.id)
        if o then
            o.visible = false
            table.insert(k.pieces, { o = o, at = v3(p.at), turn = v3(p.turn), middle = v3(p.middle), full = o.size, now = 1, key = tostring(p.piece), copy = p.copy, way = p.way, folds = p.folds, spin = p.spin, hover = p.hover, kick = p.kick })
        end
    end
    local c = w.hanging and get(w.hanging.id)
    if c then
        c.visible = false
        k.charm = { o = c, at = v3(w.hanging.at), middle = v3(w.hanging.middle), long = w.hanging.long }
    end
    k.grips = { right = bones(w.grips and w.grips.right), left = bones(w.grips and w.grips.left) }
    k.fingers = {}
    -- Where the hands sit on this one, measured from where their models have them.
    local moved = w.grips and w.grips.moved or {}
    k.moved = { hands = v3(moved.right) or vec(0, 0, 0), left = v3(moved.left) or vec(0, 0, 0) }
    -- The palms as their models have them, the way out from under them, and how the left one takes a magazine.
    local g = w.grips or {}
    local palm, out, take = g.palm or {}, g.out or {}, g.take
    k.palm = { left = v3(palm.left) or k.at.support, right = v3(palm.right) or vec(0, 0, 0) }
    k.finger, k.hole = v3(g.finger), v3(g.hole)
    k.out = { left = v3(out.left) or vec(0, -1, 0), right = v3(out.right) or vec(0, 0, -1) }
    if type(take) == "table" and k.palm.left then k.take = { at = v3(take.at), turn = v3(take.turn), out = v3(take.out), arm = cone(take.arm) } end
    k.arm = { right = cone(g.arm and g.arm.right), left = cone(g.arm and g.arm.left) }
    k.left, k.more = k.rounds or 0, (k.rounds or 0) * (set.spare or 5)
    if k.parts.body then table.insert(list, k) end
end

local function seen(k, on)
    for _, o in k.parts do
        if o.exists then
            if not on then o:hold() end
            o.visible = on
        end
    end
    k.fingers, k.second = {}, on
    if k.charm and k.charm.o.exists then
        if not on then k.charm.o:hold() end
        k.charm.o.visible = on
        k.charm.bob = nil
    end
    for _, p in k.pieces do
        if p.o.exists then
            if not on then p.o:hold() end
            p.o.visible = on
        end
    end
end

-- What skins do. A moment has lists of keys for the weapon, its parts and the added pieces, and cues for effects and sounds.
-- Everybody can look at a weapon, also without a skin.
local LOOK = {
    seconds = 3.4,
    weapon = {
        { at = 0 }, { at = 0.55, move = { -5, 5, 1 }, turn = { 14, 52, 22 } }, { at = 1.35, move = { -5, 6, 1 }, turn = { 9, 58, 30 } },
        { at = 1.95, move = { -7, 5, 2 }, turn = { 18, 20, -14 } }, { at = 2.75, move = { -7, 5, 2 }, turn = { 24, 14, -22 } }, { at = 3.4 },
    },
}
local BLADE_LOOK = {
    seconds = 2.6, around = "ring",
    weapon = { { at = 0 }, { at = 0.4, move = { -9, 9, -8 }, turn = { 20, 40, 12 } }, { at = 2.1, move = { -9, 9, -8 }, turn = { 16, 46, 16 } }, { at = 2.6 } },
    body = { { at = 0.5 }, { at = 0.95, turn = { 360, 0, 0 } }, { at = 1.3, turn = { 360, 0, 0 } }, { at = 1.9, turn = { 1080, 0, 0 } } },
}
-- What a kind does by itself when a skin doesn't say: its own way to come up, and to be looked at.
local OWN = {
    ["fold-knife"] = {
        draw = { seconds = 0.8, action = { { at = 0, turn = { 180, 0, 0 } }, { at = 0.15, turn = { 180, 0, 0 } }, { at = 0.55, turn = { -360, 0, 0 } } } },
        look = {
            seconds = 3.4, around = "ring",
            weapon = { { at = 0 }, { at = 0.4, move = { -9, 9, -8 }, turn = { 24, 38, 8 } }, { at = 2.9, move = { -9, 10, -8 }, turn = { 18, 48, 14 } }, { at = 3.4 } },
            action = { { at = 0.4 }, { at = 0.7, turn = { 180, 0, 0 } }, { at = 1.0, turn = { 180, 0, 0 } }, { at = 1.4, turn = { -360, 0, 0 } }, { at = 1.9, turn = { -360, 0, 0 } }, { at = 2.2, turn = { -540, 0, 0 } }, { at = 2.6, turn = { -720, 0, 0 } } },
            body = { { at = 0.9 }, { at = 1.5, turn = { 360, 0, 0 } }, { at = 1.9, turn = { 360, 0, 0 } }, { at = 2.5, turn = { 1080, 0, 0 } } },
        },
    },
    ["short-sword"] = {
        look = { seconds = 3.2, weapon = { { at = 0 }, { at = 0.6, move = { -10, 8, -6 }, turn = { 8, 62, 4 } }, { at = 1.4, move = { -10, 9, -6 }, turn = { 2, 66, 30 } }, { at = 2.1, move = { -11, 8, -6 }, turn = { 50, 30, -12 } }, { at = 2.6, move = { -11, 8, -6 }, turn = { 56, 26, -14 } }, { at = 3.2 } } },
    },
    ["hatchet"] = {
        look = {
            seconds = 2.8, around = "ring",
            weapon = { { at = 0 }, { at = 0.5, move = { -9, 8, -6 }, turn = { 10, 48, 6 } }, { at = 2.3, move = { -9, 9, -6 }, turn = { 6, 54, 12 } }, { at = 2.8 } },
            body = { { at = 0.7 }, { at = 1.25, turn = { -360, 0, 0 } }, { at = 1.5, turn = { -360, 0, 0 } }, { at = 2.1, turn = { -1080, 0, 0 } } },
        },
    },
}
local playing, row = {}, 0
local ZERO = vec(0, 0, 0)

-- Where a list of keys is at a time: moved by, turned by, and how large.
local function sample(keys, t)
    if not keys or #keys == 0 then return ZERO, ZERO, 1 end
    local n, i = #keys, 1
    while i < n and keys[i + 1].at <= t do i += 1 end
    local a, b = keys[i], keys[math.min(i + 1, n)]
    local span = b.at - a.at
    local u = if span > 0 then math.clamp((t - a.at) / span, 0, 1) else 0
    local function one(name)
        local p, q = v3(a[name]) or ZERO, v3(b[name]) or ZERO
        if u <= 0 or p == q then return p end
        -- It slows down where the way turns back, and goes through the keys between without a stop.
        local before, next = keys[i - 1], keys[i + 2]
        local function lean(from, mid, to, long)
            local function axis(x, y, z) return if (y - x) * (z - y) <= 0 then 0 else (z - x) / long * span end
            return vec(axis(from.x, mid.x, to.x), axis(from.y, mid.y, to.y), axis(from.z, mid.z, to.z))
        end
        local m0 = if before then lean(v3(before[name]) or ZERO, p, q, b.at - before.at) else ZERO
        local m1 = if next then lean(p, q, v3(next[name]) or ZERO, next.at - a.at) else ZERO
        local u2, u3 = u * u, u * u * u
        return p * (2 * u3 - 3 * u2 + 1) + m0 * (u3 - 2 * u2 + u) + q * (3 * u2 - 2 * u3) + m1 * (u3 - u2)
    end
    return one("move"), one("turn"), (a.size or 1) + ((b.size or 1) - (a.size or 1)) * soft(u)
end
local function line(list, t, usual)
    if not list or #list == 0 then return usual end
    for i = #list, 1, -1 do
        if t >= list[i][1] then
            local a, b = list[i], list[i + 1]
            return if b then a[2] + (b[2] - a[2]) * (t - a[1]) / (b[1] - a[1]) else a[2]
        end
    end
    return list[1][2]
end
-- Skins can have a way of their own for knives, which turn in the fingers as no rifle does.
local function how_to_look(k)
    local all = k.show.moments
    return k.blade and all["look-blade"] or k.sidearm and all["look-sidearm"] or all.look or OWN[k.name] and OWN[k.name].look or if k.blade then BLADE_LOOK else LOOK
end
-- Begin a moment. Those of the whole weapon take each other's place, and a shot goes on top of them.
local function begin(name, m, long, there)
    if not m then return end
    if name ~= "fire" and name ~= "hit" then
        for other, p in playing do
            if other ~= "fire" and other ~= "hit" and not p.stopped then p.stopped = time() end
        end
    end
    playing[name] = { m = m, from = time(), rate = m.seconds / (long or m.seconds), cue = 1, there = there }
end
local function stop(name)
    local p = playing[name]
    if p and not p.stopped then p.stopped = time() end
end
local function near_turn(v)
    return vec((v.x + 180) % 360 - 180, (v.y + 180) % 360 - 180, (v.z + 180) % 360 - 180)
end

local function show()
    if not now then
        menu.set { weapon = "", aiming = true }
        return
    end
    menu.set {
        weapon = (string.gsub(now.label or now.name, "-", " ")),
        rounds = if now.blade then -1 else now.left,
        spare = if set.endless or now.blade then -1 else now.more,
    }
end

local function take(i)
    if i == number or i ~= 0 and not list[i] then return end
    if now then seen(now, false) end
    number, now = i, list[i]
    reload_from, aim, steps, playing = nil, 0, {}, {}
    menu.set { scope = false, aiming = false }
    if now then
        drawn_at = time()
        next_at = time() + 0.45
        seen(now, true)
        local m = now.show.moments.draw or OWN[now.name] and OWN[now.name].draw
        begin("draw", m)
        if not (m and m.cues) then sound("reload-out", { volume = 0.35, pitch = 1.25 }) end
        if set.voice and set.voice ~= "" and time() > 2 then voice(set.voice, "draw") end
    end
    show()
end
on("weapon", function(name)
    if name == "" then take(0) end
    for i, k in list do
        if k.name == name then take(i) end
    end
end)

local function say(moment)
    if set.voice and set.voice ~= "" then voice(set.voice, moment) end
end

-- A banner for everybody that is knocked out. Badges called NAME-1 to NAME-5 are for that many in a row, NAME-head for a hit to the head.
local downs, last_down, shown_banner, to_say = 0, -100, 0, nil
local function banner(last)
    downs = if time() - last_down < (set.banner_seconds or 10) then downs + 1 else 1
    last_down = time()
    -- Whether it was the last one is only known a moment later.
    if not to_say then after(0.05, function() say(to_say); to_say = nil end) end
    to_say = if last then "last" elseif downs >= 3 then "streak" else "knock-out"
    local name = set.banner or now.show.banner
    if not name or name == "" or name == "none" then return end
    local tries = { name .. "-" .. math.min(downs, 5), name }
    if last_struck.head and downs == 1 then table.insert(tries, 1, name .. "-head") end
    if last then table.insert(tries, 1, name .. "-last") end
    for _, one in tries do
        if menu.badge(one) then
            shown_banner += 1
            local this = shown_banner
            menu.show("knock-out", { banner = one, banner_count = this, banner_head = last_struck.head })
            after(if last then 4 else 2.4, function()
                if shown_banner == this then menu.hide("knock-out") end
            end)
            break
        end
    end
end

-- Somebody the player has just hit is knocked out.
local left = nil
local function knocked(name)
    if now and last_struck and time() - last_struck.time < 0.4 then
        local all = now.show.moments
        if name == "last" and time() - last_down < 0.1 then downs -= 1 end
        banner(name == "last")
        begin(if all[name] then name else "down", all[name] or all.down, nil, last_struck.at)
    end
end
on("hurt", function() say("hurt") end)
on("enemies_left", function(n) left = n end)
on("beaten", function() knocked(if left == 0 then "last" else "down") end)
on("target_down", function() knocked("down") end)
on("all_found", function(kind) if kind == "target" then knocked("last") end end)

-- Where the camera points, as three directions.
local function axes()
    local way = camera.direction
    local right = vector.normalize(vector.cross(way, vec(0, 1, 0)))
    return way, right, vector.cross(right, way)
end

local function struck(hit, k, way, mark)
    local o = hit.object
    local head = false
    if o and o ~= player then
        local foe = player.data.field and player.data.field.all[o.id]
        head = foe ~= nil and hit.position.y > o.feet.y + o.tall * 0.84
        if foe and foe.team == "player" then return end
        send("hit", { object = o.id, damage = k.damage * (if head then 2.5 else 1), position = hit.position, head = head, from = player.position, by = "player" })
        if foe or o.data.target then
            last_struck = { at = hit.position, time = time(), head = head }
            begin("hit", k.show.moments.hit, nil, hit.position)
            mark.hit, mark.head = true, mark.head or head
            burst(hit.position, { count = 6, speed = 2.4, size = 0.05, color = "#ffd27a" })
            return
        end
    end
    if k.blade then
        burst(hit.position, { count = 6, speed = 2, size = 0.03, color = "#d8dce0" })
    else
        mark.walls = (mark.walls or 0) + 1
        if mark.walls < 4 then effect(k.show.effects.impact or "bullet-impact", hit.position + hit.normal * 0.02, { along = hit.normal, sound = mark.walls == 1 }) end
    end
end

local function fire()
    local k = now
    fired_at, next_at = time(), time() + 1 / k.rate
    if not k.blade then k.left -= 1 end
    local way, right, up = axes()
    local from = camera.position
    local moving = math.min(vector.magnitude(vec(player.velocity.x, 0, player.velocity.z)) / 6, 1.4) + (if player.on_ground then 0 else 1.5)
    local steady = if k.scope then 0.98 else 0.65
    local wide = math.rad((k.spread or 0) * (1 - steady * aim) * (1 + moving * 1.6 + heat * 0.8))
    local mark = {}
    local muzzle = k.parts.body:point(k.at.muzzle or vec(0, 0, 0.3), k.centre.body)
    for i = 1, k.pellets or 1 do
        local a, r = math.random() * 6.283, math.sqrt(math.random()) * wide
        local d = vector.normalize(way + right * (math.cos(a) * r) + up * (math.sin(a) * r))
        -- Past the player's own body.
        local hit = raycast(from + d * 0.45, d, k.reach or 250)
        if hit and hit.object ~= player then struck(hit, k, d, mark) end
        if not k.blade and i <= 3 and (not hit or hit.distance > 6) then
            effect(k.show.effects.tracer or "bullet-tracer", muzzle, { to = if hit then hit.position else from + d * 120, sound = false })
        end
    end
    if mark.hit then
        sound(if mark.head then "head-hit" else "hit-mark", { volume = 0.7 })
        menu.set("mark", if mark.head then 2 else 1)
        local mine = fired_at
        after(0.13, function() if fired_at == mine or time() - fired_at > 0.12 then menu.set("mark", 0) end end)
    end
    send("noise", { position = player.position, loud = if k.blade then 4 else 40 })
    for _, name in { "draw", "look", "down", "last" } do stop(name) end
    -- Several in a row can differ.
    row = if time() - (k.swung or -9) < 1.2 / k.rate + 0.45 then row + 1 else 0
    k.swung = time()
    local all = k.show.moments
    local many = if all["fire-3"] then 3 elseif all["fire-2"] then 2 else 1
    local which = row % many
    begin("fire", if which == 0 then all.fire else all["fire-" .. (which + 1)])
    sound((if k.show.shot and k.show.shot ~= "" then k.show.shot else nil) or k.sound or "shot-rifle", { pitch = 0.97 + math.random() * 0.06, volume = if k.blade then 0.6 else 0.9 })
    if k.blade then
        turn = if turn > 0 then -1 else 1
        return
    end
    effect(k.show.effects.muzzle or "muzzle-flash", muzzle, { along = way, size = if k.pellets or k.kick > 2 then 1.4 else 1, sound = false })
    local calm = 1 - 0.3 * aim
    player.pitch += k.kick * calm * 0.5
    player.yaw += (math.random() - 0.5) * k.kick * calm * 0.5
    kick = math.min(kick + 0.35 + k.kick * 0.28, 2.2)
    heat = math.min(heat + 0.25, 2)
    pull = 1
    camera.shake(math.min(0.03 + k.kick * 0.025, 0.16))
    if k.pump then after(0.32, function() if now == k then sound("reload-bolt", { volume = 0.6 }) end end) end
    show()
end

local function reload()
    local k = now
    if not k or k.blade or reload_from or k.left >= k.rounds or (k.more <= 0 and not set.endless) then return end
    reload_from = time()
    say("reload")
    local m = k.show.moments.reload
    begin("reload", m, k.reload)
    stop("look")
    steps = if m and m.cues then {} else { { 0.16, "reload-out" }, { 0.62, "reload-in" }, { 0.84, "reload-bolt" } }
end

local function loading(k)
    local t = (time() - reload_from) / k.reload
    while steps[1] and t >= steps[1][1] do
        sound(steps[1][2], { volume = 0.7 })
        table.remove(steps, 1)
    end
    if t < 1 then return t end
    local need = if set.endless then k.rounds - k.left else math.min(k.rounds - k.left, k.more)
    k.left += need
    if not set.endless then k.more -= need end
    reload_from = nil
    show()
    return 1
end

-- A charm is a weight on a cord. It is followed in the player's view, so a turn of the view swings it the other way.
local function swing(k, by, dt)
    local c = k.charm
    local way, right, up = axes()
    local from = k.parts.body:point(c.at, k.centre.body) - camera.position
    local hook = vec(vector.dot(from, right), vector.dot(from, up), vector.dot(from, way))
    local down = vec(-right.y, -up.y, -way.y)
    if not c.bob then c.bob, c.was = hook + down * c.long, hook + down * c.long end
    local yaw, pitch = math.rad(-by.x), math.rad(-by.y)
    local function turned(p)
        p = vec(p.x - p.z * yaw, p.y, p.z + p.x * yaw)
        return vec(p.x, p.y + p.z * pitch, p.z - p.y * pitch)
    end
    local bob, was = turned(c.bob), turned(c.was)
    -- Each step brings the weight down, slows it a little, and keeps the cord as long as it is.
    local next = bob + (bob - was) * math.exp(-2.2 * dt) + down * (9.8 * dt * dt)
    local d = next - hook
    d = if vector.magnitude(d) > 1e-5 then vector.normalize(d) else down
    -- It doesn't swing into the weapon.
    if d.x > 0.25 then d = vector.normalize(vec(0.25, d.y, d.z)) end
    c.was, c.bob = bob, hook + d * c.long
    local u = vec(-d.x, -d.y, d.z)
    local roll = -math.asin(math.clamp(u.x, -1, 1))
    c.o:hold(hook, vec(math.deg(math.atan2(u.z, u.y)), 0, math.deg(roll)), -c.middle)
end

-- Hands know some poses by name, and how they hold this weapon: grip, and ready with the index finger along its side.
local function pose_of(k, side, name)
    return k.grips[side][name] or POSES[side][name] or k.grips[side].grip
end
-- The fingers go from one pose of a list to the next. Bones are only turned when something changes.
local function bend(k, side, keys, at, usual)
    local o = k.parts[if side == "right" then "hands" else "left"]
    if not o or not k.grips[side].grip then return end
    local a, b, u = usual, usual, 0
    if keys and #keys > 0 then
        local i = 1
        while i < #keys and keys[i + 1].at <= at do i += 1 end
        local p, q = keys[i], keys[i + 1]
        a = p.pose
        b = if q then q.pose else a
        u = if q then soft(math.clamp((at - p.at) / (q.at - p.at), 0, 1)) else 0
        if at < p.at then u = 0 end
        -- To let go, the thumb first swings out and then past the weapon.
        local open = if string.find(a, "loose") then a elseif string.find(b, "loose") then b else nil
        local half = open and "half " .. open
        if half and a ~= b and k.grips[side][half] and (a == "grip" or b == "grip" or a == "magazine" or b == "magazine" or a == "ready" or b == "ready") then
            if u < 0.5 then b, u = half, u * 2 else a, u = half, u * 2 - 1 end
        end
    end
    local f = k.fingers[side]
    if f and f.a == a and f.b == b and math.abs(f.u - u) < 0.002 then return end
    if a == b and f and f.a == f.b and f.a == a then return end
    k.fingers[side] = { a = a, b = b, u = u }
    o:bend(pose_of(k, side, a), pose_of(k, side, b), u)
end
-- The arm goes from the wrist to an elbow that stays near the body, however the hand is turned. But no wrist bends further than it can:
-- then the elbow comes along.
local ELBOW = { right = { vec(0.3, -0.4, -0.02), vec(0.15, -0.2, 0.3) }, left = { vec(-0.2, -0.44, 0.1), vec(0.0, -0.22, 0.5) } }
local function reach(k, side, hand, arm)
    local wrist = k.at["wrist_" .. side]
    local room = k.arm[side]
    if not hand or not arm or not wrist or not room then return end
    local straight, most = room.way, room.cos
    local u = k.with_magazine or 0
    if side == "left" and u > 0 and k.take and k.take.arm then
        straight = vector.normalize(straight + (k.take.arm.way - straight) * u)
        most += (k.take.arm.cos - most) * u
    end
    local way, right, up = axes()
    local centre = k.centre[if side == "right" then "hands" else "left"]
    local function seen_at(p)
        local from = hand:point(p, centre) - camera.position
        return vec(vector.dot(from, right), vector.dot(from, up), vector.dot(from, way))
    end
    local w = seen_at(wrist)
    local e = ELBOW[side]
    local d = vector.normalize(w - (e[1] + (w - e[2]) * 0.35))
    local n = vector.normalize(seen_at(wrist - straight) - w)
    local cos = vector.dot(d, n)
    if cos < most then
        -- As far from straight as it may be, in the direction of the elbow.
        local aside = d - n * cos
        aside = if vector.magnitude(aside) > 1e-4 then vector.normalize(aside) else vec(0, 1, 0)
        d = n * most + aside * math.sqrt(1 - most * most)
    end
    if side == "right" and k.spins > 0 then
        -- What spins on the finger needs all the room on the palm's side.
        local o = seen_at(wrist + k.out.right) - w
        local short = 0.3 * k.spins + vector.dot(d, o) + (k.spins - 1) * 0.5
        if short > 0 then d = vector.normalize(d - o * short) end
    end
    arm:hold(w, vec(math.deg(math.asin(math.clamp(d.y, -1, 1))), math.deg(math.atan2(-d.x, d.z)), 0), -k.centre[if side == "right" then "arm" else "left-arm"])
end

-- A hand leaves straight away from what it holds, and only then goes where it wants to. Moves are in centimetres here.
local AWAY = { { at = 0, pose = "grip" }, { at = 1, pose = "loose" }, { at = 4, pose = "loose" }, { at = 9, pose = "cup" } }
local function leaving(rest, out, by)
    local far = vector.magnitude(by)
    local free = soft(math.clamp((far - 6) / 10, 0, 1))
    return rest + out * (math.clamp(far - 1, 0, 6) * 0.01 * (1 - free)) + vec(-by.x, by.y, by.z) * (0.01 * free)
end
-- The left hand on its way to the magazine, with it, and back.
local function carried(list, at, rest, rest_turn, rest_out, take, mag)
    local w = 0
    for _, c in list do
        w = math.max(w, math.clamp((at - (c[1] - 0.3)) / 0.24, 0, 1) * (1 - math.clamp((at - (c[2] + 0.07)) / 0.3, 0, 1)))
    end
    if w <= 0 then return rest, rest_turn, 0 end
    local u = soft(math.clamp((w - 0.2) / 0.6, 0, 1))
    local from = rest + rest_out * (0.06 * soft(math.min(w * 3, 1)))
    local to = take.at + mag + take.out * (0.06 * soft(math.min((1 - w) * 3, 1)))
    return from + (to - from) * u, rest_turn + (take.turn - rest_turn) * u, u
end
local function carry_poses(k, list)
    k.carry_poses = k.carry_poses or {}
    local known = k.carry_poses[list]
    if known then return known end
    local out = {}
    for _, c in list do
        for _, one in { { -0.38, "grip" }, { -0.29, "loose" }, { -0.24, "loose" }, { -0.14, "magazine loose" }, { -0.07, "magazine loose" }, { 0.0, "magazine" } } do table.insert(out, { at = c[1] + one[1], pose = one[2] }) end
        for _, one in { { 0, "magazine" }, { 0.08, "magazine loose" }, { 0.16, "magazine loose" }, { 0.28, "loose" }, { 0.37, "loose" }, { 0.46, "grip" } } do table.insert(out, { at = c[2] + one[1], pose = one[2] }) end
    end
    k.carry_poses = { [list] = out }
    return out
end

-- Every part sits in the view, measured from the camera: right, up and ahead in metres.
local function pose(k, t, dt)
    -- What moments add up to.
    local now_time, light, reveal = time(), 0, 1
    local body_by, body_turn, mag_by, mag_turn, mag_size, act_by, act_turn = ZERO, ZERO, ZERO, ZERO, 1, ZERO, ZERO
    local left_by, left_turn, right_by, right_turn = ZERO, ZERO, ZERO, ZERO
    local fingers, left_fingers, left_seen = nil, nil, not k.blade
    local carry, carry_at = nil, 0
    local whole_by, whole_turn, around = ZERO, ZERO, nil
    k.spins = 0
    local own = {}
    for name, p in playing do
        local m, at = p.m, (now_time - p.from) * p.rate
        local much = if p.stopped then 1 - (now_time - p.stopped) / 0.16 else 1
        if at > m.seconds or much <= 0 then
            playing[name] = nil
            continue
        end
        while m.cues and m.cues[p.cue] and m.cues[p.cue].at <= at and not p.stopped do
            local c = m.cues[p.cue]
            p.cue += 1
            if c.sound then sound(c.sound, { volume = c.volume, pitch = c.pitch }) end
            if c.effect then
                local place = if c.place == "there" then p.there else k.parts.body:point(k.at[c.place or "muzzle"] or k.at.muzzle or k.at.tip or ZERO, k.centre.body)
                if place then effect(c.effect, place, { size = c.size, sound = false }) end
            end
        end
        local function add(keys)
            local by, turn, size = sample(keys, at)
            if p.stopped then by, turn, size = by * much, near_turn(turn) * much, 1 + (size - 1) * much end
            return by, turn, size
        end
        if m.weapon then
            local by, turn = add(m.weapon)
            -- Skins are made with long weapons in mind, so small ones come closer to be seen.
            if k.blade and (name == "look" or name == "last") and k.show.moments and k.show.moments[name] == m then
                local near = math.clamp(math.min(at, m.seconds - at) / 0.7, 0, 1) * if p.stopped then much else 1
                by += vec(-0.015, 0.03, -0.12) * (near * near * (3 - 2 * near))
            end
            whole_by, whole_turn = whole_by + by, whole_turn + turn
        end
        if m.body then
            local by, turn = add(m.body)
            body_by, body_turn, around = body_by + by, body_turn + turn, if m.on_finger and k.hole then k.hole else k.at[m.around or "grip"]
        end
        if m.on_finger and k.finger then
            local u = line(m.on_finger, at, 0)
            u = u * u * (3 - 2 * u) * much
            local hole = k.hole or k.at[m.around or "grip"] or ZERO
            local to = k.finger - hole
            -- Without a hole for the finger it turns in the air beside the hand.
            if not k.hole then to = vec(0, 0.14, 0.1) - k.out.right * 0.1 - hole end
            around, k.spins = hole, u
            body_by += vec(-to.x, to.y, to.z) * (100 * u)
        end
        if m.magazine then
            local by, turn, size = add(m.magazine)
            mag_by, mag_turn, mag_size = mag_by + by, mag_turn + turn, mag_size * size
        end
        if m.action then
            local b, t = add(m.action)
            act_by, act_turn = act_by + b, act_turn + t
        end
        if m.left and (not k.blade or string.sub(name, 1, 4) == "look") then
            local b, t = add(m.left)
            left_by, left_turn = left_by + b, left_turn + t
            left_seen = true
        end
        if m.right then
            local b, t = add(m.right)
            right_by, right_turn = right_by + b, right_turn + t
        end
        if not p.stopped then
            if m.fingers then fingers = { m.fingers, at } end
            if m.left_fingers then left_fingers = { m.left_fingers, at } end
            if m.carry then carry, carry_at = m.carry, at end
        end
        if m.pieces then table.insert(own, { m = m, at = at, much = much, stopped = p.stopped }) end
        light = math.max(light, line(m.light, at, 0) * much)
        reveal = math.min(reveal, 1 - (1 - line(m.reveal, at, 1)) * much)
    end
    local shown = k.show.moments
    local yaw, pitch = player.yaw, player.pitch
    local by = vec((yaw - (last_yaw or yaw) + 180) % 360 - 180, pitch - (last_pitch or pitch), 0)
    last_yaw, last_pitch = yaw, pitch
    sway = vec(ease(sway.x, math.clamp(by.x / dt * 0.008, -2.5, 2.5), 10, dt), ease(sway.y, math.clamp(by.y / dt * 0.008, -2, 2), 10, dt), 0)
    local flat = vector.magnitude(vec(player.velocity.x, 0, player.velocity.z))
    local walk = if player.on_ground then math.min(flat / 5, 1.2) else 0.2
    local beat, free = time() * 9, 1 - aim * 0.9
    local eye = k.at.eye or vec(0, 0.1, -0.2)
    local long = (k.at.muzzle or vec(0, 0, 0.2)).z
    local hip = if k.blade then vec(0.15, -0.17, 0.4) elseif long > 0.35 then vec(0.13, -0.205, 0.33) else vec(0.11, -0.16, 0.42)
    local sights = vec(-eye.x, -eye.y, -eye.z)
    local a = soft(aim)
    local place = hip + (sights - hip) * a
    place += vec(math.sin(beat * 0.5) * 0.008 * walk, -math.abs(math.cos(beat * 0.5)) * 0.008 * walk + math.sin(time() * 1.6) * 0.0016, 0) * free
    place += vec(sway.x * 0.004, -sway.y * 0.004, -0.028 * kick * (1 - 0.45 * a)) + vec(0, 0.004 * kick, 0) * free
    -- Blades look up and to the middle, as an arm in front of the body holds them.
    local tilt = (if k.blade then vec(38, 22, 6) else ZERO) + vec(1.7 * kick * (1 - 0.75 * a) + sway.y * 0.6 * free, 2.2 * (1 - a) + sway.x * 0.7 * free, sway.x * 0.8 * free)
    -- Coming up, loading and striking.
    local rise = math.clamp((time() - drawn_at) / 0.4, 0, 1)
    if rise < 1 and not (shown.draw and shown.draw.weapon) then
        local d = 1 - soft(rise)
        place += vec(0.02, -0.22, -0.05) * d
        tilt += vec(-38, 14, -12) * d
    end
    local out, back = 0, 0
    if t then
        local d = soft(math.clamp(t / 0.14, 0, 1)) * (1 - soft(math.clamp((t - 0.86) / 0.14, 0, 1)))
        local m = shown.reload
        if not (m and m.weapon) then
            -- Its left side and the well of the magazine look at the player.
            place += vec(-0.05, 0.06, 0) * d
            tilt += vec(17, 26, -24) * d
        end
        if not (m and m.magazine) then
            out = soft(math.clamp((t - 0.2) / 0.14, 0, 1)) * (1 - soft(math.clamp((t - 0.5) / 0.12, 0, 1)))
            mag_by += vec(-4, -16, -5) * (soft(math.clamp((t - 0.3) / 0.1, 0, 1)) * (1 - soft(math.clamp((t - 0.44) / 0.12, 0, 1))))
        end
        if not (m and (m.left or m.carry)) then carry, carry_at = { { 0.2 * k.reload, 0.63 * k.reload } }, t * k.reload end
        back = soft(math.clamp((t - 0.72) / 0.06, 0, 1)) * (1 - soft(math.clamp((t - 0.82) / 0.05, 0, 1)))
    end
    local since = time() - fired_at
    if k.blade and since < 0.4 and not (shown.fire and shown.fire.weapon) then
        local d = math.sin(math.min(since / 0.4, 1) * math.pi)
        place += vec(-0.16 * turn * d - 0.05 * d, 0.05 * d, 0.13 * d)
        tilt += vec(-10, 42 * turn, 35 * turn) * d
    elseif k.pump and since > 0.25 and since < 0.75 and not t then
        local d = math.sin((since - 0.25) / 0.5 * math.pi)
        back = d
        tilt += vec(2, 0, 5) * d
    end
    -- Drawn back from a wall in front of it.
    if k.gap and k.gap < long + 0.25 then
        local d = math.clamp((long + 0.25 - k.gap) / (long + 0.25), 0, 1) * (1 - a)
        place += vec(0, -0.03, -0.16) * d
        tilt += vec(34, 0, 0) * d
    end
    back = math.max(back, pull)
    -- Aimed, a weapon only does a little of what it does in front of the player.
    local calm = 1 - a * 0.85
    place += whole_by * 0.01 * calm
    tilt += whole_turn * calm
    local turned = body_by ~= ZERO or body_turn ~= ZERO
    local pivot = around or ZERO
    local joint = { pivot + vec(-body_by.x, body_by.y, body_by.z) * 0.01, body_turn }
    -- The patterns of a skin read how bright they are and how much of them has appeared from the colour.
    light = math.clamp(math.max(light, kick * 0.9), 0, 4)
    local seen_as = if reveal >= 1 and light < 0.02 then "" else string.format("#%02x%02x01", math.floor(reveal * 255), math.floor(light / 4 * 255))
    local tint = if k.show.moments and k.skin and not k.show.drawn then seen_as else ""
    local new_tint = tint ~= (k.tint or "")
    k.tint = tint
    for p, o in k.parts do
        local from = k.centre[p]
        if k.moved[p] then from += k.moved[p] end
        if new_tint and not MINE[p] then o.tint = if tint == "" then nil else tint end
        -- The origin of the weapon, seen from the middle of this part, is what sits in the hand.
        if p == "magazine" and k.at.magazine_way then from += k.at.magazine_way * out end
        if p == "action" and k.at.action_way then from += k.at.action_way * back end
        if p == "magazine" and (mag_by ~= ZERO or mag_turn ~= ZERO or mag_size ~= (k.mag_size or 1)) then
            if mag_size ~= (k.mag_size or 1) then
                k.mag_size, k.mag_full = mag_size, k.mag_full or o.size
                o.size = k.mag_full * math.max(mag_size, 0.01)
            end
            o:hold(place, tilt, { joint, { from - pivot + vec(-mag_by.x, mag_by.y, mag_by.z) * 0.01, mag_turn } })
        elseif p == "action" and (act_by ~= ZERO or act_turn ~= ZERO) then
            local hinge = k.at.hinge or from
            o:hold(place, tilt, { joint, { hinge - pivot + vec(-act_by.x, act_by.y, act_by.z) * 0.01, act_turn }, { from - hinge } })
        elseif p == "hands" and (right_by ~= ZERO or right_turn ~= ZERO) then
            o:hold(place, tilt, { { vec(-right_by.x, right_by.y, right_by.z) * 0.01, right_turn }, { from } })
        elseif p == "left" and (left_by ~= ZERO or left_turn ~= ZERO or carry) then
            local palm = k.palm.left or from
            local at_rest = palm + k.moved.left
            local spot, spun = leaving(at_rest, k.out.left, left_by), left_turn * soft(math.clamp((vector.magnitude(left_by) - 2) / 6, 0, 1))
            if carry then
                local mag = (k.at.magazine_way or ZERO) * out + vec(-mag_by.x, mag_by.y, mag_by.z) * 0.01
                local take = k.take or { at = (k.at.magazine or palm) + vec(0, -0.14, 0), turn = ZERO, out = vec(0, -1, 0) }
                spot, spun, k.with_magazine = carried(carry, carry_at, spot, spun, k.out.left, take, mag)
            end
            o:hold(place, tilt, { { spot, spun }, { from - k.moved.left - palm } })
        elseif p == "arm" or p == "left-arm" then
            -- They follow their hands, below.
        elseif turned and p ~= "hands" and p ~= "left" then
            o:hold(place, tilt, { joint, { from - pivot } })
        else
            o:hold(place, tilt, -from)
        end
    end
    if not carry then k.with_magazine = 0 end
    -- A knife leaves the left hand out of sight until it is needed.
    if k.second ~= left_seen and k.parts.left then
        k.second = left_seen
        k.parts.left.visible = left_seen
        if k.parts["left-arm"] then k.parts["left-arm"].visible = left_seen end
    end
    -- Without anything else the left hand opens before it leaves, and closes when it is back.
    bend(k, "right", fingers and fingers[1], fingers and fingers[2], "grip")
    if left_fingers then
        bend(k, "left", left_fingers[1], left_fingers[2], "grip")
    elseif carry then
        bend(k, "left", carry_poses(k, carry), carry_at, "grip")
    else
        bend(k, "left", AWAY, math.min(vector.magnitude(left_by) / 1.5, 9), "grip")
    end
    reach(k, "right", k.parts.hands, k.parts.arm)
    if left_seen then reach(k, "left", k.parts.left, k.parts["left-arm"]) end
    for _, p in k.pieces do
        local by, turn, size = ZERO, ZERO, 1
        for _, m in own do
            local keys = m.m.pieces[p.key] or m.m.pieces.all
            if keys then
                local b, t, s = sample(keys, m.at - p.copy * (m.m.stagger or 0))
                if m.stopped then b, t, s = b * m.much, near_turn(t) * m.much, 1 + (s - 1) * m.much end
                by, turn, size = by + b, turn + t, size * s
            end
        end
        -- What stands around the barrel would be in the way of the sights.
        if p.folds then size *= 1 - 0.5 * a end
        if math.abs(size - p.now) > 0.01 or (size == 1 and p.now ~= 1) then
            p.now = size
            p.o.size = p.full * math.max(size, 0.01)
        end
        if new_tint then p.o.tint = if tint == "" then nil else tint end
        local high = by.y * 0.01 + p.kick * kick + p.hover * math.sin(now_time * 1.9 + p.copy * 0.9 + #p.key)
        p.o:hold(place, tilt, {
            joint,
            { p.at - pivot, p.turn },
            { vec(-by.x * p.way * 0.01, high, by.z * 0.01), vec(turn.x, (turn.y + p.spin * now_time % 360) * p.way, turn.z * p.way) },
            { p.middle * size },
        })
    end
    if k.charm then swing(k, by, dt) end
end

function update(dt)
    if #list == 0 then return end
    if number == 0 and not hidden and drawn_at < 0 then take(1) end
    usual_fov = usual_fov or camera.fov
    for i = 1, math.min(#list, 9) do
        if input.pressed(tostring(i)) then take(i) end
    end
    if #list > 1 and (input.pressed(next_key) or input.pressed("pad_y")) then take(number % #list + 1) end
    local k = now
    if not k then return end
    if not player.enabled or not player.exists then
        if not hidden then
            hidden = true
            seen(k, false)
            camera.fov = usual_fov
        end
        return
    elseif hidden then
        hidden = false
        seen(k, true)
    end
    if (input.pressed(look_key) or input.pressed("pad_up")) and not reload_from and time() - drawn_at > 0.4 then
        begin("look", how_to_look(k))
        say("look")
    end
    if input.pressed(reload_key) or input.pressed("pad_x") then reload() end
    local t = if reload_from then loading(k) else nil
    if input.pressed("primary") and not k.blade and k.left <= 0 and not reload_from then
        if k.more > 0 or set.endless then
            reload()
        else
            sound("dry-click", { volume = 0.7 })
            say("empty")
        end
    elseif (if k.auto then input.down("primary") else input.pressed("primary")) and time() >= next_at and not reload_from and (k.blade or k.left > 0) then
        fire()
    end
    local wants = input.down("secondary") and not reload_from and not k.blade and time() - drawn_at > 0.3
    local before = aim
    aim = math.clamp(aim + (if wants then 1 else -1) * dt / (if k.scope then 0.22 else 0.15), 0, 1)
    if wants then stop("look") end
    if aim ~= before then
        -- Closer by the same factor whatever the usual view is.
        local zoom = 1 + ((k.zoom or 1.2) - 1) * soft(aim)
        camera.fov = math.deg(2 * math.atan(math.tan(math.rad(usual_fov) / 2) / zoom))
        menu.set { aiming = aim > 0.5, scope = (k.scope and aim > 0.9) or false }
        if k.scope then
            for _, o in k.parts do o.visible = aim <= 0.9 end
            for _, p in k.pieces do p.o.visible = aim <= 0.9 end
            if k.charm then k.charm.o.visible = aim <= 0.9 end
        end
    end
    kick = ease(kick, 0, 11, dt)
    heat = math.max(heat - dt * 2.2, 0)
    pull = math.max(pull - dt * 14, 0)
    -- A wall in front is looked for a few times a second.
    k.look = (k.look or 0) - dt
    if k.look <= 0 then
        k.look = 0.05
        local hit = raycast(camera.position + camera.direction * 0.45, camera.direction, 1)
        k.goal = if hit and hit.object ~= player then hit.distance + 0.45 else 2
    end
    k.gap = ease(k.gap or 2, k.goal or 2, 14, dt)
    pose(k, t, dt)
end

-- Any moment by its name, for looking at a skin while somebody makes it.
on("try_moment", function(name)
    local k = now
    if not k then return end
    playing, reload_from, kick, pull = {}, nil, 0, 0
    drawn_at = -10
    local all = k.show.moments
    if name == "draw" then
        local i = number
        number = -1
        take(i)
    elseif name == "reload" and not k.blade then
        k.left = 0
        reload()
    elseif string.sub(name, 1, 4) == "fire" then
        k.swung, k.left = time(), math.max(k.left, 1)
        row = (tonumber(string.sub(name, 6)) or 1) - 2
        fire()
    elseif name == "look" then
        begin("look", all.look or how_to_look(k))
    else
        begin(name, all[name] or name == "last" and all.down or nil, nil, camera.position + camera.direction * 4.5 - vec(0, 0.3, 0))
    end
end)

function saving()
    local all = {}
    for i, k in list do all[i] = { k.left, k.more } end
    return { number = number, all = all }
end
function loaded(s)
    if usual_fov then camera.fov = usual_fov end
    if not s then return end
    for i, a in s.all do
        if list[i] then list[i].left, list[i].more = a[1], a[2] end
    end
    number = -1
    if now then seen(now, false) end
    now = nil
    take(s.number)
end
