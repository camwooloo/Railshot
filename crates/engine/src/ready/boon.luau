-- A ring that gives whoever steps into it a gift for a while, and fills again. Made for the block boon-ring, and champions of the script champion.
-- Settings in data: gives ("haste", "power", "mending" or "mixed" for another one each time), again (60 seconds), first (20), seconds (18).
-- The next gift floats over the ring. Every champion can take it, also those that the computer plays.
local set = self.data
local KINDS = {
    { name = "haste", color = "#ffe06a", icon = "bolt", words = "Haste" },
    { name = "power", color = "#ff6a8a", icon = "flame", words = "Power" },
    { name = "mending", color = "#8affa0", icon = "heart", words = "Mending" },
}
local number, on_at, lit, count = self.id % 3, set.first or 20, false, 0
local base = self.position
local gem, mark

local function kind()
    for _, k in KINDS do
        if k.name == set.gives then return k end
    end
    return KINDS[number % 3 + 1]
end

function start()
    gem = spawn{ name = "Boon", shape = "crystal", material = "glowing", size = vec(0.5, 0.95, 0.5), position = base + vec(0, 1.3, 0), tint = kind().color, glow = 1.6, solid = false, visible = false }
    local M = player.data.lanes
    mark = { id = self.id, at = base, on = false, icon = "star", color = kind().color }
    if M then
        M.marks = M.marks or {}
        table.insert(M.marks, mark)
    end
    every(0.1, function()
        if not lit then
            if time() >= on_at then
                lit = true
                number += 1
                gem.tint, gem.visible = kind().color, true
                mark.on, mark.color = true, kind().color
                local circle = effect("magic-circle", base, { size = 0.8, color = kind().color })
                after(1.5, function() circle:stop() end)
            end
            return
        end
        local field = player.data.field
        for id, u in if field then field.all else {} do
            if u.kind == "champion" and not u.hidden and u.at then
                local d = u.at - base
                if d.x * d.x + d.z * d.z < 3.2 and math.abs(d.y) < 2.5 then
                    lit, on_at, mark.on = false, time() + (set.again or 60), false
                    gem.visible = false
                    send("boon", { object = id, kind = kind().name, words = kind().words, seconds = set.seconds or 18 })
                    sound("power_up", { at = base, volume = 0.8 })
                    effect("level-up", base, { size = 0.8, color = kind().color })
                    break
                end
            end
        end
    end)
end

function update(dt)
    if not lit then return end
    gem.position = base + vec(0, 1.35 + math.sin(time() * 2) * 0.12, 0)
    gem.rotation = vec(0, time() * 90 % 360, 0)
end

function saving() return { gem = gem, number = number, lit = lit, on_at = on_at } end
function loaded(s)
    if not s then return end
    if s.gem ~= gem and gem.exists then gem:destroy() end
    gem, number, lit, on_at = s.gem, s.number, s.lit, s.on_at
    gem.visible = lit
    mark = { id = self.id, at = base, on = lit, icon = "star", color = kind().color }
    local M, marks = player.data.lanes, { mark }
    if M then
        for _, m in M.marks or {} do
            if m.id ~= self.id then table.insert(marks, m) end
        end
        M.marks = marks
    end
end
