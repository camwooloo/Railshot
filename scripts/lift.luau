-- A platform that goes up and down and carries the player.
local home = self.position

function update()
    self.position = home + vec(0, 1.6 - 1.6 * math.cos(time() * 0.9), 0)
end
