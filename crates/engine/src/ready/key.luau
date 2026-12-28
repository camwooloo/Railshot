-- A key to pick up. Doors whose data has the same key name open with it. Settings in data: key ("key").
local home = self.position

function update(dt)
    self.rotation += vec(0, 80 * dt, 0)
    self.position = home + vec(0, math.sin(time() * 2) * 0.08, 0)
end

function touched(other)
    if other == player and self.exists then
        player.data.keys = player.data.keys or {}
        player.data.keys[self.data.key or "key"] = true
        sound("unlock", { pitch = 1.3 })
        send("say", { words = "You found a key", seconds = 2 })
        burst(self.position, { count = 14, color = "#ffd24a" })
        self:destroy()
    end
end
