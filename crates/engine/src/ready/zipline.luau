-- A cable to ride along. The player takes hold by jumping, holding jump in the air or pressing use near it, jumps off with jump,
-- and lets go with crouch, which keeps all speed for two seconds.
-- Settings in data: to ({0, -4, -30}, where it ends, counted from the object), speed (18 m/s), both (true: rides the way the player looks, false: only towards the end), grab (false. true: whoever is in the air near it takes hold by itself), color.
local set = self.data
local way = set.to or { 0, -4, -30 }
local from = self.position
local to = from + vec(way[1], way[2], way[3])
local long = vector.magnitude(to - from)
local along = vector.normalize(to - from)
local humming
-- Jump, held since before the last ride, doesn't take hold again.
local fresh = true

-- The cable itself: a thin rod that lies between the two ends.
local flat = math.sqrt(along.x ^ 2 + along.z ^ 2)
local cable = spawn { name = "Cable", shape = "box", material = "steel", tint = set.color, size = vec(0.05, 0.05, long), position = (from + to) / 2, solid = false,
    rotation = vec(-math.deg(math.atan2(along.y, flat)), math.deg(math.atan2(along.x, along.z)), 0) }

function update()
    if not input.down("jump") then fresh = true end
    if player.action == "ride" then
        fresh = false
        return
    end
    if humming then
        stop_sound("wind")
        humming = false
    end
    local hands = player.position + vec(0, 2, 0)
    local at = math.clamp(vector.dot(hands - from, along), 0, long)
    if vector.magnitude(from + along * at - hands) > 1.5 then return end
    local asked = input.pressed("use") or input.pressed("jump") or (fresh and input.down("jump") and not player.on_ground)
    if not asked and not (set.grab and not player.on_ground) then return end
    -- The way the player looks or goes.
    local turn = math.rad(player.yaw)
    local look = vec(-math.sin(turn), 0, -math.cos(turn))
    if vector.magnitude(player.velocity) > 4 then look = player.velocity end
    local back = set.both ~= false and vector.dot(look, along) < 0
    if (back and at < 3) or (not back and at > long - 3) then return end
    local speed = set.speed or 18
    if player:ride(if back then to else from, if back then from else to, speed) then
        sound("hit/metal", { at = hands, volume = 0.5, pitch = 1.5 })
        sound("wind", { loop = true, volume = 0.35 })
        humming = true
    end
end
