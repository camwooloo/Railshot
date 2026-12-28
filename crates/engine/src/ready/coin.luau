-- Something to pick up: it turns, bobs, and is collected by the player.
-- Settings in data: kind ("coin", "gem", ...), value (1), color of the sparks, still (true: doesn't move).
local home = self.position
local offset = home.x + home.z
local kind, value = self.data.kind or "coin", self.data.value or 1

function start()
    send("expect", { kind = kind, value = value })
end

if not self.data.still then
    function update(dt)
        self.rotation += vec(0, 120 * dt, 0)
        self.position = home + vec(0, math.sin(time() * 2.5 + offset) * 0.1, 0)
    end
end

function touched(other)
    if other == player and self.exists then
        send("found", { kind = kind, value = value })
        send("coin", value)
        burst(self.position, { count = 10, color = self.data.color or "#ffd24a" })
        self:destroy()
    end
end
