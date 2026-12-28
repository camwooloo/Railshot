-- The player comes back here after a fall. Use it on something with solid=false.
local used = false

function touched(other)
    if other == player and not used then
        used = true
        sound("checkpoint")
        burst(self.position, { count = 18, color = "#7af09a" })
        send("checkpoint", player.position)
    end
end
