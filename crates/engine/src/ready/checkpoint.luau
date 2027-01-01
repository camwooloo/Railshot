-- The player comes back here after a fall. Use it on something with solid=false.
-- Settings in data: saves (true: also saves the game), slot ("auto", the saved game it writes).
local used = false

function touched(other)
    if other == player and not used then
        used = true
        sound("checkpoint")
        burst(self.position, { count = 18, color = "#7af09a" })
        send("checkpoint", player.position)
        -- A moment later, so that everything else has heard of it.
        if self.data.saves then
            after(0.1, function() save.write(self.data.slot or "auto") end)
        end
    end
end

function saving() return used end
function loaded(was) used = was or false end
