-- Lets the player hold and fire weapons in first person: aim, fire, reload, and change between several. The op "weapons" in change_scene puts it in with its parts.
-- Keys: primary fires, secondary aims, r or pad_x reloads, q or pad_y takes the next one, and 1 to 9 pick one.
-- Settings in data: weapons (made by the op; each may change damage, rate, rounds, reload, kick, spread, pellets, auto, reach, zoom), reload_key, next_key, endless (true: never runs out), spare (magazines for each, 5).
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
}
local reload_key, next_key = set.reload_key or "r", set.next_key or "q"
local PARTS = { "body", "magazine", "action", "hands" }
local list, number, now = {}, 0, nil
local fired_at, next_at, reload_from, drawn_at = -10, 0, nil, -10
local aim, kick, turn, pull, sway, heat = 0, 0, 0, 0, vec(0, 0, 0), 0
local steps, usual_fov, last_yaw, last_pitch, last_shot = {}, nil, nil, nil, {}
local hidden = false
menu.show("hud-gun", { weapon = "", rounds = 0, spare = 0, aiming = false, scope = false, mark = 0 })

local function v3(a) return if a then vec(a[1], a[2], a[3]) else nil end
local function soft(t) return t * t * (3 - 2 * t) end
local function ease(from, to, rate, dt) return from + (to - from) * (1 - math.exp(-rate * dt)) end

for _, w in set.weapons or {} do
    local k = table.clone(KINDS[w.name] or KINDS.rifle)
    for name, value in w do
        if name ~= "parts" and name ~= "points" then k[name] = value end
    end
    k.parts, k.at = {}, {}
    for _, p in PARTS do
        local one = w.parts and w.parts[p]
        local o = one and get(one.id)
        if o then
            k.parts[p], k.at[p] = o, v3(one.centre)
            o.visible = false
        end
    end
    for name, value in w.points or {} do k.at[name] = v3(value) end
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
    reload_from, aim, steps = nil, 0, {}
    menu.set { scope = false, aiming = false }
    if now then
        drawn_at = time()
        next_at = time() + 0.45
        seen(now, true)
        sound("reload-out", { volume = 0.35, pitch = 1.25 })
    end
    show()
end
on("weapon", function(name)
    if name == "" then take(0) end
    for i, k in list do
        if k.name == name then take(i) end
    end
end)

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
            mark.hit, mark.head = true, mark.head or head
            burst(hit.position, { count = 6, speed = 2.4, size = 0.05, color = "#ffd27a" })
            return
        end
    end
    if k.blade then
        burst(hit.position, { count = 6, speed = 2, size = 0.03, color = "#d8dce0" })
    else
        mark.walls = (mark.walls or 0) + 1
        if mark.walls < 4 then effect("bullet-impact", hit.position + hit.normal * 0.02, { along = hit.normal, sound = mark.walls == 1 }) end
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
    local muzzle = k.parts.body:point(k.at.muzzle or vec(0, 0, 0.3), k.at.body)
    for i = 1, k.pellets or 1 do
        local a, r = math.random() * 6.283, math.sqrt(math.random()) * wide
        local d = vector.normalize(way + right * (math.cos(a) * r) + up * (math.sin(a) * r))
        -- Past the player's own body.
        local hit = raycast(from + d * 0.45, d, k.reach or 250)
        if hit and hit.object ~= player then struck(hit, k, d, mark) end
        if not k.blade and i <= 3 and (not hit or hit.distance > 6) then
            effect("bullet-tracer", muzzle, { to = if hit then hit.position else from + d * 120, sound = false })
        end
    end
    if mark.hit then
        sound(if mark.head then "head-hit" else "hit-mark", { volume = 0.7 })
        menu.set("mark", if mark.head then 2 else 1)
        local mine = fired_at
        after(0.13, function() if fired_at == mine or time() - fired_at > 0.12 then menu.set("mark", 0) end end)
    end
    send("noise", { position = player.position, loud = if k.blade then 4 else 40 })
    sound(k.sound or "shot-rifle", { pitch = 0.97 + math.random() * 0.06, volume = if k.blade then 0.6 else 0.9 })
    if k.blade then
        turn = if turn > 0 then -1 else 1
        return
    end
    effect("muzzle-flash", muzzle, { along = way, size = if k.pellets or k.kick > 2 then 1.4 else 1, sound = false })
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
    steps = { { 0.16, "reload-out" }, { 0.62, "reload-in" }, { 0.84, "reload-bolt" } }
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

-- Every part sits in the view, measured from the camera: right, up and ahead in metres.
local function pose(k, t, dt)
    local yaw, pitch = player.yaw, player.pitch
    local by = vec((yaw - (last_yaw or yaw) + 180) % 360 - 180, pitch - (last_pitch or pitch), 0)
    last_yaw, last_pitch = yaw, pitch
    sway = vec(ease(sway.x, math.clamp(by.x / dt * 0.008, -2.5, 2.5), 10, dt), ease(sway.y, math.clamp(by.y / dt * 0.008, -2, 2), 10, dt), 0)
    local flat = vector.magnitude(vec(player.velocity.x, 0, player.velocity.z))
    local walk = if player.on_ground then math.min(flat / 5, 1.2) else 0.2
    local beat, free = time() * 9, 1 - aim * 0.9
    local eye = k.at.eye or vec(0, 0.1, -0.2)
    local long = (k.at.muzzle or vec(0, 0, 0.2)).z
    local hip = if k.blade then vec(0.16, -0.17, 0.42) elseif long > 0.35 then vec(0.13, -0.205, 0.33) else vec(0.11, -0.16, 0.42)
    local sights = vec(-eye.x, -eye.y, -eye.z)
    local a = soft(aim)
    local place = hip + (sights - hip) * a
    place += vec(math.sin(beat * 0.5) * 0.008 * walk, -math.abs(math.cos(beat * 0.5)) * 0.008 * walk + math.sin(time() * 1.6) * 0.0016, 0) * free
    place += vec(sway.x * 0.004, -sway.y * 0.004, -0.028 * kick * (1 - 0.45 * a)) + vec(0, 0.004 * kick, 0) * free
    local tilt = vec(1.7 * kick * (1 - 0.75 * a) + sway.y * 0.6 * free, 2.2 * (1 - a) + sway.x * 0.7 * free, sway.x * 0.8 * free)
    -- Coming up, loading and striking.
    local rise = math.clamp((time() - drawn_at) / 0.4, 0, 1)
    if rise < 1 then
        local d = 1 - soft(rise)
        place += vec(0.02, -0.22, -0.05) * d
        tilt += vec(-38, 14, -12) * d
    end
    local out, back = 0, 0
    if t then
        local d = soft(math.clamp(t / 0.14, 0, 1)) * (1 - soft(math.clamp((t - 0.86) / 0.14, 0, 1)))
        place += vec(-0.03, 0.02, 0.02) * d
        tilt += vec(13, 9, 24) * d
        out = soft(math.clamp((t - 0.16) / 0.16, 0, 1)) * (1 - soft(math.clamp((t - 0.44) / 0.18, 0, 1)))
        back = soft(math.clamp((t - 0.72) / 0.06, 0, 1)) * (1 - soft(math.clamp((t - 0.82) / 0.05, 0, 1)))
    end
    local since = time() - fired_at
    if k.blade and since < 0.4 then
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
    for p, o in k.parts do
        local from = k.at[p]
        -- The origin of the weapon, seen from the middle of this part, is what sits in the hand.
        if p == "magazine" and k.at.magazine_way then from += k.at.magazine_way * out end
        if p == "action" and k.at.action_way then from += k.at.action_way * back end
        o:hold(place, tilt, -from)
    end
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
    if input.pressed(reload_key) or input.pressed("pad_x") then reload() end
    local t = if reload_from then loading(k) else nil
    if input.pressed("primary") and not k.blade and k.left <= 0 and not reload_from then
        if k.more > 0 or set.endless then reload() else sound("dry-click", { volume = 0.7 }) end
    elseif (if k.auto then input.down("primary") else input.pressed("primary")) and time() >= next_at and not reload_from and (k.blade or k.left > 0) then
        fire()
    end
    local wants = input.down("secondary") and not reload_from and not k.blade and time() - drawn_at > 0.3
    local before = aim
    aim = math.clamp(aim + (if wants then 1 else -1) * dt / (if k.scope then 0.22 else 0.15), 0, 1)
    if aim ~= before then
        -- Closer by the same factor whatever the usual view is.
        local zoom = 1 + ((k.zoom or 1.2) - 1) * soft(aim)
        camera.fov = math.deg(2 * math.atan(math.tan(math.rad(usual_fov) / 2) / zoom))
        menu.set { aiming = aim > 0.5, scope = (k.scope and aim > 0.9) or false }
        if k.scope then
            for _, o in k.parts do o.visible = aim <= 0.9 end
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
