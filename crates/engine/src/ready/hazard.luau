-- Hurts the player who touches it: spikes, fire, water that is too deep.
function start()
    send("danger")
end

function touched(other)
    if other == player then
        send("hurt", self.position)
        if self.data.fall then player.position -= vec(0, 40, 0) end
    end
end
