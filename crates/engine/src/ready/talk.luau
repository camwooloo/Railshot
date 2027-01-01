-- Somebody to talk to. They turn to the player, and say one line after the other when the player presses the button for "use".
-- Settings in data: lines ({"Hello!", "Nice day."}), who (their name), near (2.8 m).
local lines = self.data.lines or { "Hello!" }
local at, turned, shown = 0, self.rotation.y, false

function update(dt)
    local gap = player.position - self.position
    local flat = vec(gap.x, 0, gap.z)
    local near = vector.magnitude(flat) < (self.data.near or 2.8) and math.abs(gap.y) < 3
    if near then
        local want = math.deg(math.atan2(flat.x, flat.z))
        local by = (want - turned + 540) % 360 - 180
        if math.abs(by) > 1 then
            turned += by * math.min(dt * 6, 1)
            self.rotation = vec(0, turned, 0)
        end
        if input.pressed("use") then
            at = at % #lines + 1
            sound("confirm", { volume = 0.5, pitch = 0.9 + at * 0.05 })
            send("talked", { who = self.data.who or self.name, line = at })
        end
        local words = if at == 0 then `Press {input.label("use")} to talk` else lines[at]
        text("talk", if at > 0 and self.data.who then `{self.data.who}:  {words}` else words, { x = 0.5, y = 0.84, size = 28 })
        shown = true
    elseif shown then
        shown, at = false, 0
        text("talk")
    end
end

function saving() return turned end
function loaded(t) turned = t or turned end
