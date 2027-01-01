-- A small creature that wanders around its place, runs after the player when they come near, and hurts on touch.
-- Jumping on it beats it. Settings in data: speed (2.6), sees (7 m), roams (3 m).
local home, size = self.position, self.size
local speed, sees, roams = self.data.speed or 2.6, self.data.sees or 7, self.data.roams or 3
local place, goal, rest = home, home, 0
local awake, beaten, hop = false, false, math.random() * 6

function start()
    send("danger")
end

local function beat()
    beaten = true
    sound("splash", { at = place, pitch = 1.5, volume = 0.8 })
    burst(place, { count = 18, color = self.data.color or "#8af07a", speed = 4 })
    player.velocity = vec(player.velocity.x, 7.5, player.velocity.z)
    camera.shake(0.2)
    send("beaten", 1)
    self:destroy()
end

function touched(other)
    if beaten or other ~= player then return end
    if player.position.y > place.y + size.y * 0.05 and player.velocity.y < 0.5 and not player.on_ground then
        beat()
    else
        send("hurt", place)
    end
end

function update(dt)
    if beaten then return end
    local gap = player.position - place
    local flat = vec(gap.x, 0, gap.z)
    local far = vector.magnitude(flat)
    -- Out of reach: sleep, so that it costs nothing.
    if far > 45 then return end
    local sees_now = far < sees and math.abs(gap.y) < 3 and vector.magnitude(place - home) < sees + roams
    if sees_now and not awake then sound("jump", { at = place, pitch = 0.6, volume = 0.6 }) end
    awake = sees_now
    if awake then
        goal = place + flat
    elseif time() > rest then
        rest = time() + 1.5 + math.random() * 2.5
        local turn = math.random() * 6.283
        goal = home + vec(math.sin(turn), 0, if self.data.line then 0 else math.cos(turn)) * roams
    end
    hop += dt * (if awake then 13 else 7)
    local jump = math.max(math.sin(hop), 0)
    local way = vec(goal.x - place.x, 0, goal.z - place.z)
    local left = vector.magnitude(way)
    if left > 0.1 and jump > 0 then
        way = way / left
        local next = place + way * math.min(left, (if awake then speed * 1.6 else speed) * dt)
        local wall = raycast(place, way, size.x * 0.5 + 0.15)
        -- Never over an edge.
        local ground = raycast(next + way * size.x * 0.4, vec(0, -1, 0), size.y * 0.5 + 0.6)
        if (not wall or wall.object == player or wall.object == self) and ground then place = next else rest = 0 end
        self.rotation = vec(0, math.deg(math.atan2(way.x, way.z)), 0)
    end
    self.position = place + vec(0, jump * 0.28, 0)
end

function saving() return { place = place, goal = goal, awake = awake } end
function loaded(s)
    if s then place, goal, awake = s.place, s.goal, s.awake end
end
