-- Something to shoot at: it falls back when it has been hit enough, and may stand up again.
-- Settings in data: health (30), again (seconds until it stands up again; without it, it stays down and counts as found), slide ([x, y, z]: how far it moves to and fro), pace (seconds for that, 3).
local set = self.data
set.target = true
local home, turned = self.position, self.rotation
local health, left = set.health or 30, set.health or 30
local way = if set.slide then vec(set.slide[1], set.slide[2], set.slide[3]) else nil
local tall = self.size.y
local down, fall, shaken, counted = false, 0, 0, false

function start()
    if not set.again then send("expect", { kind = "target", value = 1 }) end
end

-- It turns around its foot, so its middle goes along a bow.
local function stand()
    local a = math.rad(fall * 82 + shaken * math.sin(time() * 60) * 3)
    local yaw = math.rad(turned.y)
    local back = vec(math.sin(yaw), 0, math.cos(yaw)) * -math.sin(a)
    local place = home + (if way then way * (0.5 - 0.5 * math.cos(time() / (set.pace or 3) * math.pi)) else vec(0, 0, 0))
    self.position = place + (back + vec(0, math.cos(a) - 1, 0)) * tall * 0.5
    self.rotation = vec(turned.x - math.deg(a), turned.y, turned.z)
end

on("hit", function(h)
    if h.object ~= self.id or down then return end
    left -= h.damage
    shaken = 1
    sound("bullet-metal", { at = self.position, volume = 0.5 })
    if left > 0 then return end
    down = true
    sound("knock-out", { at = self.position, volume = 0.8 })
    send("target_down", self.id)
    if set.again then
        after(set.again, function()
            down, left = false, health
        end)
    elseif not counted then
        counted = true
        send("found", { kind = "target", value = 1 })
    end
end)

function update(dt)
    local goal = if down then 1 else 0
    if fall == goal and shaken == 0 and (down or not way) then return end
    fall = if goal > fall then math.min(fall + dt * 5, 1) else math.max(fall - dt * 3, 0)
    shaken = math.max(shaken - dt * 5, 0)
    stand()
end

function saving() return { left = left, down = down, counted = counted } end
function loaded(s)
    if s then
        left, down, counted = s.left, s.down, s.counted
        fall = if down then 1 else 0
        -- One that was about to stand up again does so now.
        if down and set.again then down, left = false, health end
        stand()
    end
end
