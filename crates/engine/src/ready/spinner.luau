-- Turns all the time. Settings in data: speed ({0, 45, 0} degrees a second around X, Y and Z).
local speed = self.data.speed or { 0, 45, 0 }

function update(dt)
    self.rotation += vec(speed[1], speed[2], speed[3]) * dt
end
