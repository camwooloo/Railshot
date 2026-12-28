-- A coin that turns, bobs, and is picked up by the player.
local home = self.position
local offset = home.x

function update(dt)
    self.rotation += vec(0, 120 * dt, 0)
    self.position = home + vec(0, math.sin(time() * 2.5 + offset) * 0.12, 0)
end

function touched(other)
    if other == player then
        send("coin", 1)
        self:destroy()
    end
end
