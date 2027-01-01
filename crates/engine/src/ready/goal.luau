-- Ends the game when the player reaches it.
-- Settings in data: needs_all (true: everything has to be found and all enemies beaten first), words (what it says), next (a scene to go on with).
local here = false
local function reached()
    send("goal", { needs = self.data.needs_all, words = self.data.words, next = self.data.next })
end

function touched(other)
    if other == player then
        here = true
        reached()
    end
end
function untouched(other)
    if other == player then here = false end
end

-- Whoever already stands here when the last thing is done has reached it too.
local function done()
    after(0.1, function()
        if here then reached() end
    end)
end
on("all_found", done)
on("enemies_left", function(n)
    if n == 0 then done() end
end)
