-- A platform that shakes and falls soon after the player steps on it, and comes back later.
-- Settings in data: holds (0.7 seconds), back (3 seconds).
local home = self.position
local began = nil

function touched(other)
    if other == player and not began and player.position.y > home.y then
        began = time()
        sound("break", { at = home, volume = 0.5, pitch = 0.8 })
    end
end

function update()
    if not began then return end
    local t, holds, back = time() - began, self.data.holds or 0.7, self.data.back or 3
    if t < holds then
        self.position = home + vec(math.sin(t * 70) * 0.03, 0, math.cos(t * 61) * 0.03)
    elseif t < holds + 1.6 then
        self.position = home - vec(0, 9 * (t - holds) ^ 2, 0)
    elseif t < holds + back then
        self.visible = false
        self.solid = false
    else
        self:move_to(home)
        self.visible = true
        self.solid = true
        began = nil
    end
end

function saving() return began end
function loaded(t) began = t end
