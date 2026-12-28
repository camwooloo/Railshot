-- A ripe pumpkin: walk into it to pick it.
function touched(other)
    if other == player then
        send("pumpkin", 1)
        self:destroy()
    end
end
