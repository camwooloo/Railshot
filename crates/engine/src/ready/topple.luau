-- A 3D character who falls over like a real body when something quick runs into them, and gets up again.
-- Settings in data: hard (3, metres a second that it takes), rest (2 s on the ground, 0 to stay there).
-- Other scripts can do it too: send("fall", {who="Guard", push=vec(0, 2, -5)}).
local function fall(push)
    if self.fallen then
        return
    end
    self:fall(push)
    local rest = self.data.rest or 2
    if rest > 0 then
        after(rest, function()
            if self.exists then
                self:get_up()
            end
        end)
    end
end

function touched(other)
    local known, speed = pcall(function() return other.velocity end)
    if known and vector.magnitude(speed) > (self.data.hard or 3) then
        fall(speed * 0.8 + vec(0, 1.5, 0))
    end
end

on("fall", function(what)
    if type(what) == "table" and what.who == self.name then
        fall(what.push)
    end
end)
