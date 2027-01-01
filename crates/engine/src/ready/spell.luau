-- Magic for a character: light gathers at the hands, a circle of shards turns on the ground, and a ball of light flies ahead and bursts.
-- Put it on the character. A key casts it if the character is the player's body, and send("cast", id) from any script.
-- Settings in data: key ("q", or the name of an action), color ("#7ad0ff"), speed (16 m/s), range (22 m), rest (1.6 s between two spells).
-- What it hits is told to all scripts by send("spell_hit", {object = o, position = p, caster = id}).
local key, color = self.data.key or "q", self.data.color or "#7ad0ff"
local speed, range, rest = self.data.speed or 16, self.data.range or 22, self.data.rest or 1.6
local SHARDS = 9
-- Everything is made once and used again and again, so that a spell costs next to nothing.
local ball, lamp, shards = nil, nil, {}
-- Seconds since the spell began, or nil. Then where the ball flies.
local since, ready_at, from, way, flown = nil, 0, nil, nil, 0
local trail, middle, tall, grown = 0, nil, 1.75, 0
-- A new size makes the physical side of an object again. So shards keep their size, and the ball grows in steps.
local function grow(size)
    if size ~= grown then
        grown = size
        ball.size = vec(size, size, size)
    end
end

local function front()
    local yaw = math.rad(self.rotation.y)
    return vec(math.sin(yaw), 0, math.cos(yaw))
end

-- Between two spells everything waits unseen at the character. Far away it would stretch the shadows over the whole way there.
local function gather(seen)
    ball.visible, ball.position = seen, self.position
    lamp.light, lamp.position = 0, self.position
    for _, s in shards do s.visible, s.position = seen, self.position - vec(0, tall * 0.6, 0) end
end

local function hide()
    since, way = nil, nil
    gather(false)
end

function start()
    tall = self.size.y
    ball = spawn{name="Spell", shape="sphere", material="glowing", position=self.position, size=vec(0.1, 0.1, 0.1), tint=color, glow=2.5, solid=false, visible=false}
    lamp = spawn{name="Spell light", shape="none", position=self.position, solid=false, light={color=color, intensity=0, range=7, bounce=false}}
    for i = 1, SHARDS do
        shards[i] = spawn{name="Spell shard", shape="crystal", material="glowing", position=self.position, size=vec(0.05, 0.22, 0.05), tint=color, glow=1.6, solid=false, visible=false}
    end
end

local function cast()
    if since or time() < ready_at then return end
    since, flown, trail, ready_at = 0, 0, 0, time() + rest
    middle = self.position
    self:animate("Cast")
    gather(true)
    sound("power_up", { at = middle, pitch = 0.8, volume = 0.5 })
end

on("cast", function(id) if id == self.id then cast() end end)

local function finish(place, object)
    burst(place, { count = 34, speed = 6, size = 0.09, color = color })
    burst(place, { count = 12, speed = 2, size = 0.16, color = "#ffffff" })
    sound("break", { at = place, pitch = 1.3, volume = 0.8 })
    camera.shake(0.18)
    send("spell_hit", { object = object, position = place, caster = self.id })
    hide()
end

function update(dt)
    if not since then
        if input.pressed(key) then cast() end
        return
    end
    since += dt
    local feet = self.position - vec(0, self.size.y * 0.5, 0)
    local ahead = front()
    -- The circle opens, turns ever faster, and flies apart when the ball leaves.
    local open = math.min(since / 0.35, 1)
    local gone = math.clamp((since - 0.84) / 0.30, 0, 1)
    for i, s in shards do
        local a = i / SHARDS * math.pi * 2 + since * (1.5 + since * 3)
        local wide = tall * (0.30 + 0.16 * open + 0.55 * gone)
        -- Out of the ground at first, and back into it at the end.
        local high = -0.10 + 0.14 * open + 0.16 * open * math.abs(math.sin(since * 5 + i)) + 0.45 * gone - 1.1 * gone * gone
        s.position = feet + vec(math.sin(a) * wide, tall * high, math.cos(a) * wide)
        s.rotation = vec(math.deg(since * 4 + i), math.deg(a), 20)
    end
    if since < 0.84 then
        -- It grows between the hands: first beside the hip, then above the head, as the movement goes.
        local up = math.clamp((since - 0.36) / 0.31, 0, 1)
        up = up * up * (3 - 2 * up)
        from = feet + ahead * tall * (0.20 - 0.10 * up) + vec(0, tall * (0.60 + 0.42 * up), 0)
        grow(0.05 + 0.17 * math.floor(since / 0.84 * 16) / 16)
        ball.position = from
        lamp.position, lamp.light = from, 10 * since
        return
    end
    if not way then
        way = ahead
        from = feet + ahead * tall * 0.38 + vec(0, tall * 0.74, 0)
        sound("whoosh", { at = from, pitch = 1.1, volume = 0.8 })
        camera.shake(0.08)
    end
    local step = speed * dt
    local hit = raycast(from, way, step + 0.15)
    if hit and hit.object ~= self and (hit.object ~= player or not player.exists) then
        finish(hit.position, hit.object)
        return
    end
    from += way * step
    flown += step
    trail += dt
    grow(0.26)
    ball.position = from
    lamp.position, lamp.light = from, 14
    if trail > 0.025 then
        trail = 0
        burst(from - way * 0.12, { count = 4, speed = 0.9, size = 0.07, color = color })
    end
    if flown > range then finish(from, nil) end
end

-- A spell that was on its way is over after a saved game is loaded.
function loaded()
    ready_at = 0
    hide()
end
