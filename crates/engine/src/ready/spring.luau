-- Throws the player up. Settings in data: power (13 m/s).
local size = self.size
local foot = self.position.y - size.y / 2
local pressed = 1

function touched(other)
    if other == player and pressed >= 1 then
        local v = player.velocity
        player.velocity = vec(v.x, self.data.power or 13, v.z)
        sound("spring", { at = self.position })
        burst(self.position, { count = 6, color = "#ffffff", speed = 2 })
        pressed = 0
    end
end

function update(dt)
    if pressed < 1 then
        pressed = math.min(pressed + dt * 2.2, 1)
        local high = 1 - math.cos(pressed * 14) * 0.45 * (1 - pressed)
        self.size = vec(size.x, size.y * high, size.z)
        self:move_to(vec(self.position.x, foot + size.y * high / 2, self.position.z))
    end
end

function loaded()
    self.size = size
    self:move_to(vec(self.position.x, foot + size.y / 2, self.position.z))
end
