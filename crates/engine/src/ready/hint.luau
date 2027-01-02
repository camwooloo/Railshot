-- Shows a few words while the player is in this zone, such as how to do something. Use it on an object with shape "none" and solid=false.
-- Settings in data: words ("Press [dash] to dash". A name in square brackets becomes the button that the player has for it), y (0.78, how far down the screen), once (true: only the first time).
local seen = false

function touched(other)
    if other ~= player or seen then return end
    local words = string.gsub(self.data.words or "", "%[([%w_]+)%]", function(action) return input.label(action) end)
    text("hint", words, { x = 0.5, y = self.data.y or 0.78, size = 24 })
end

function untouched(other)
    if other ~= player then return end
    text("hint")
    seen = self.data.once == true
end

function saving() return seen end
function loaded(was) seen = was or false end
