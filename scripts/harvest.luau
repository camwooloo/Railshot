-- Counts the pumpkins that have been picked.
local total, picked = 0, 0

local function show()
    local words = if picked == total then "All pumpkins are in!" else "Pumpkins " .. picked .. " / " .. total
    text("harvest", words, { x = 0.5, y = 0.07, size = 30, color = "#fff3c4" })
end

after(0, function()
    total = #find_all("Pumpkin")
    show()
end)

on("pumpkin", function(n)
    picked += n
    show()
end)
