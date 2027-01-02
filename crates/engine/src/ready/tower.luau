-- A tower of a lane: shoots at whoever comes near, troops first, and champions who hurt a friend next to it. Needs the script lanes in the scene.
-- While no troops of the other side are near, it hardly takes any harm, so bring some. One behind another can only be hurt once that has fallen.
-- Settings in data: team ("player" or "enemy"), name, lane and order (1 is the first to fall, lanes as in the script lanes),
-- health (1350), damage (30), rest (1.1 s), range (17 m), worth (110, for each champion), color, shots_from (metres up, from its size if left out).
-- core: true makes it the heart of a base. It can be hurt when all towers of one lane are down, and its side loses when it falls.
-- In a game without lanes it works too, as in tower defence: put it where troops walk by.
local set = self.data
local team = set.team or "enemy"
local core = set.core == true
local lane, order = set.lane, set.order or 1
local range, rest, damage = set.range or 17, set.rest or 1.1, set.damage or 30
local field = player.data.field or { all = {}, turns = {}, left = 0 }
player.data.field = field
local all = field.all
local size = self.size
local u = {
    who = self, kind = if core then "core" else "tower", team = team, name = set.name or (if core then "the heart" else "a tower"), lane = lane, order = order,
    at = self.position - vec(0, size.y * 0.5, 0), tall = size.y, wide = math.min(size.x, size.z) * 0.36, aim = 0.35,
}
u.max = set.health or (if core then 2800 else 1350)
u.health = u.max
all[self.id] = u
local up = set.shots_from or size.y * 0.78
local color = set.color or (if team == "player" then "#ff9a3c" else "#36f0c0")
local ready, row, last = 0, 0, nil
local glow = self.glow

local function gap_to(o)
    local at = o.at or o.who.feet
    local d = at - u.at
    return vector.magnitude(vec(d.x, 0, d.z)) - (o.wide or 0.5)
end

-- Whether everything that has to fall before this one has fallen.
local function open()
    if not core and not lane then return true end
    local left, lanes = {}, {}
    for _, o in all do
        if o.kind == "tower" and o.team == team and o.lane and o.health > 0 then
            if core then left[o.lane] = true elseif o.lane == lane and o.order < order then return false end
        end
    end
    if not core then return true end
    local M = player.data.lanes
    local many = M and M.ways and #M.ways or 0
    for i = 1, many do
        if not left[i] then return true end
    end
    return many == 0
end

local function fall(h)
    u.health, u.hidden = 0, true
    local at = u.at
    send("fallen", { id = self.id, name = u.name, kind = u.kind, team = team, at = at, by = h.who, worth = set.worth or (if core then 0 else 110), shared = true })
    all[self.id] = nil
    effect("explosion", at + vec(0, size.y * 0.35, 0), { size = math.clamp(size.y / 5, 1, 2.6) })
    effect("smoke-column", at, { size = 0.8 })
    if vector.magnitude(camera.position - at) < 60 then camera.shake(0.7) end
    self.visible, self.solid, self.light = false, false, 0
    -- What is left of it keeps burning for a while.
    for i = 1, 7 do
        local a, r = i * 0.9, size.x * 0.2 + (i % 3) * 0.5
        local w = 0.5 + (i * 7 % 5) * 0.14
        spawn{ name = "Rubble", shape = "box", material = "stone", size = vec(w, w * 0.6, w * 0.8), position = at + vec(math.sin(a) * r, w * 0.2, math.cos(a) * r), rotation = vec(i * 23, i * 51, i * 13), solid = false }
    end
end

local shut = 0
on("hit", function(h)
    if h.object ~= self.id or u.health <= 0 or h.by == team then return end
    local by = h.who and all[h.who]
    if not open() then
        if by and by.you and time() > shut then
            shut = time() + 4
            sound("cancel", { volume = 0.4 })
            send("say", { words = if core then "Clear one lane first" else "The tower before it still stands", seconds = 2 })
        end
        return
    end
    -- Alone nobody gets far.
    local backed = h.by == "test"
    for _, o in all do
        if o.kind == "troop" and o.team ~= team and gap_to(o) < 20 then backed = true break end
    end
    local M = player.data.lanes
    if not (M and M.ways and #M.ways > 0) then backed = true end
    if by then
        by.seen_hit = self.id
        if by.you and not backed and time() > shut then
            shut = time() + 6
            send("say", { words = "Bring troops: without them a tower hardly takes any harm", seconds = 2.5 })
        end
    end
    -- Late in a match they no longer hold as well.
    local late = if M and M.crumble then math.max(0, M.time / 60 - M.crumble) * 0.25 else 0
    u.health -= h.damage * (if backed then 1 + late else 0.12)
    u.hurt = time()
    if u.health <= 0 then fall(h) end
end)

local function look()
    if u.health <= 0 or time() < ready then return end
    local best, most = nil, math.huge
    for id, o in all do
        if o.team ~= team and o.kind ~= "camp" and o.kind ~= "giant" and not o.hidden and (o.health or 1) > 0 then
            local gap = gap_to(o)
            if gap < range then
                local score = gap + (if id == last then -4 else 0)
                if o.kind == "champion" then
                    -- They are safe behind their troops, until they hurt somebody of this side here.
                    score += if (o.attacks_until or 0) > time() then -40 else 40
                end
                if score < most then best, most = id, score end
            end
        end
    end
    if best ~= last then row = 0 end
    last = best
    if not best then
        if self.glow ~= glow then self.glow = glow end
        return
    end
    ready = time() + rest
    local o = all[best]
    -- Each shot in a row at the same champion hurts more.
    row = if o.kind == "champion" then math.min(row + 1, 6) else 0
    local M = player.data.lanes
    if not M then return end
    table.insert(M.shots, { at = u.at + vec(0, up, 0), speed = 26, to = best, team = team, who = self.id, damage = damage * (if o.kind == "champion" then 0.9 + row * 0.25 else 1.5), size = 0.42, color = color, big = true })
    if vector.magnitude(camera.position - u.at) < 45 then sound("magic-blast", { at = u.at + vec(0, up, 0), volume = 0.35, pitch = 1.3 }) end
    if o.you and row == 1 then sound("warning", { volume = 0.4 }) end
end

function start()
    after(self.id % 10 / 50, function() every(0.2, look) end)
end

function saving() return { health = u.health } end
function loaded(s)
    field = player.data.field
    all = field.all
    if s then u.health = s.health end
    all[self.id] = if u.health > 0 then u else nil
    u.hidden = u.health <= 0
end
