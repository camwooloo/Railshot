-- Ends the game when the player reaches it.
-- Settings in data: needs_all (true: everything has to be found and all enemies beaten first), words (what it says), next (a scene to go on with).
function touched(other)
    if other == player then
        send("goal", { needs = self.data.needs_all, words = self.data.words, next = self.data.next })
    end
end
