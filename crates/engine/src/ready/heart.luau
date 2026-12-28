-- Gives the player hearts back. Settings in data: value (1).
local home = self.position

function update(dt)
    self.rotation += vec(0, 90 * dt, 0)
    self.position = home + vec(0, math.sin(time() * 2.2 + home.x) * 0.1, 0)
end

function touched(other)
    if other == player and self.exists then
        send("heal", self.data.value or 1)
        burst(self.position, { count = 12, color = "#ff5a78" })
        self:destroy()
    end
end
