-- Goes to and fro and carries the player. For platforms, lifts and moving dangers.
-- Settings in data: to ({0, 3, 0}, how far from its place), seconds (4, for one way), wait (0.5), shift (0 to 1, where it begins).
local home = self.position
local to = self.data.to or { 0, 3, 0 }
local seconds, wait = self.data.seconds or 4, self.data.wait or 0.5

function update()
    local round = 2 * (seconds + wait)
    local t = (time() + (self.data.shift or 0) * round) % round
    if t > seconds + wait then t = round - wait - t end
    local k = math.clamp(t / seconds, 0, 1)
    self.position = home + vec(to[1], to[2], to[3]) * (k * k * (3 - 2 * k))
end
