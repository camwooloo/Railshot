-- Lets the player fight back against those with the script enemy. Put it in the scene's scripts, or on an object to give settings.
-- With a body that can move, the attack is a blow with the hands at whoever is near: three in a row end in a heavy one. Otherwise it is a flash of light from the middle of the view.
-- Settings in data: attack ("strike", "bolt", or "auto"), key ("primary", the main action) and dodge ("secondary"), each a key or the name of an action, damage (20), reach (2.3 m, or 60 m for bolts), rest (seconds between two bolts, 0.22), color, hearts (3).
local set = if self then self.data else {}
local key, dodge, damage = set.key or "primary", set.dodge or "secondary", set.damage or 20
local color = set.color or "#ffd27a"
if set.hearts then player.data.max_hearts = set.hearts end
local body = player.body
local attack = set.attack
if attack ~= "strike" and attack ~= "bolt" then
    attack = if body and table.find(body.animations, "Strike") then "strike" else "bolt"
end
local reach = set.reach or (if attack == "bolt" then 60 else 2.3)
local rest = set.rest or 0.22
local ready_at, row, last, wanted = 0, 0, 0, -1

local function flat(v) return vec(v.x, 0, v.z) end
local function unit(v)
    local m = vector.magnitude(v)
    return if m > 0.001 then v / m else vec(0, 0, 1)
end
local function front()
    local a = math.rad(player.facing)
    return vec(-math.sin(a), 0, -math.cos(a))
end
local function all()
    local list = {}
    local field = player.data.field
    for _, other in if field then field.all else {} do
        if other.team ~= "player" and other.who.exists then table.insert(list, other.who) end
    end
    return list
end

-- Whoever is right in front of the player or close to the middle of the view, with nothing in between.
local function aimed(from, way, hit)
    if hit and hit.object ~= player and player.data.field and player.data.field.all[hit.object.id] then return hit end
    local best, most = nil, 1
    for _, e in all() do
        local to = e.position - from
        local along = vector.dot(to, way)
        local near = vector.magnitude(flat(e.feet - player.position)) < 2.3 and vector.dot(unit(flat(e.feet - player.position)), unit(flat(way))) > 0.5
        local off = if near then 0.5 else vector.magnitude(to - way * along) / (0.4 + along * 0.025)
        if along > 0 and along < reach and off < most then
            if e:sees(player, { far = reach + 6, angle = 360 }) then best, most = { object = e, position = e.position }, off end
        end
    end
    return best or hit
end

local function bolt()
    ready_at = time() + rest
    local from, way = camera.position, camera.direction
    -- Past the player's own shoulder, for cameras behind them.
    from += way * math.max(0, vector.dot(player.position + vec(0, 1.4, 0) - from, way))
    local hit = aimed(from, way, raycast(from + way * 0.45, way, reach))
    sound("whoosh", { pitch = 1.7, volume = 0.5 })
    camera.shake(0.06)
    send("noise", { position = player.position, loud = 16 })
    if not hit then return end
    burst(hit.position, { count = 10, speed = 3, size = 0.05, color = color })
    if hit.object ~= player then send("hit", { object = hit.object.id, damage = damage, from = player.position, by = "player" }) end
end

local function strike()
    row = if time() - last < 1.1 then row % 3 + 1 else 1
    last = time()
    local heavy = row == 3
    local pace = if heavy then 1.7 else 1.6
    local long = body:animate(if heavy then "Smash" else "Strike", { speed = pace })
    ready_at = time() + long * (if heavy then 0.85 else 0.68)
    -- Towards whoever is nearest, and not behind the back.
    local near, gap = nil, reach + 1.6
    for _, e in all() do
        local way = flat(e.feet - player.position)
        local far = vector.magnitude(way)
        if vector.dot(unit(way), front()) < -0.35 then far += 1.5 end
        if far < gap and math.abs(e.feet.y - player.position.y) < 1.6 then near, gap = e, far end
    end
    if near then
        local way = unit(flat(near.feet - player.position))
        player.facing = math.deg(math.atan2(-way.x, -way.z))
    end
    local ahead = front()
    if not near or gap > 1.1 then player.velocity = ahead * (if heavy then 4 else 5.5) + vec(0, player.velocity.y, 0) end
    sound("whoosh", { pitch = if heavy then 0.8 else 1.1, volume = 0.7 })
    send("swing", { from = player.position })
    after((if heavy then 0.72 else 0.29) / pace, function()
        local struck = false
        for _, e in all() do
            local way = e.feet - player.position
            local far = vector.magnitude(flat(way))
            if far < reach * (if heavy then 1.2 else 1) and math.abs(way.y) < 1.8 and (far < 0.8 or vector.dot(unit(flat(way)), ahead) > 0.3) then
                struck = true
                send("hit", { object = e.id, damage = if heavy then damage * 2 else damage, from = player.position, by = "player" })
            end
        end
        if heavy then burst(player.position + ahead * 1.2 + vec(0, 0.2, 0), { count = 18, speed = 4, color = color }) end
        if struck then camera.shake(if heavy then 0.45 else 0.2) end
    end)
end

function update()
    if not player.enabled then return end
    -- A press just before the last blow is over still counts.
    if input.pressed(key) then wanted = time() end
    if time() >= ready_at then
        if attack == "bolt" then
            if input.down(key) then bolt() end
        elseif time() - wanted < 0.25 then
            wanted = -1
            strike()
        end
    end
    if input.pressed(dodge) and time() > (player.data.safe_until or 0) + 0.35 then
        local way = flat(player.velocity)
        way = if vector.magnitude(way) > 0.5 then unit(way) else -front()
        player.velocity = way * 11 + vec(0, player.velocity.y, 0)
        player.data.safe_until = time() + 0.4
        ready_at = math.max(ready_at, time() + 0.25)
        if body and vector.dot(way, front()) < 0 and table.find(body.animations, "Dodge") then body:animate("Dodge", { speed = 1.8 }) end
        sound("whoosh", { pitch = 1.4, volume = 0.5 })
    end
end
