-- Counts the coins, and brings the player back after a fall.
local total, found = 0, 0
local start = player.position

local function show()
    text("coins", "Coins " .. found .. " / " .. total, { x = 0.5, y = 0.07, size = 30, color = "#fff3c4" })
end

function start_count()
    total = #find_all("Coin")
    show()
end
after(0, start_count)

on("coin", function(n)
    found += n
    show()
end)

function update()
    if player.position.y < -8 then
        player.position = start
    end
end
