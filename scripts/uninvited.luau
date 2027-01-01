-- The scene "uninvited": the cutscene "welcome" sends "thrown" at the right moment, and the pilgrim really falls down the steps.
on("thrown", function()
    local pilgrim = find("Pilgrim")
    if pilgrim then
        pilgrim:fall(vec(0.6, 2.6, 5.5))
    end
end)

on("cutscene_end", function(name)
    if name == "welcome" then
        after(0.3, function()
            local pilgrim = find("Pilgrim")
            if pilgrim and pilgrim.fallen then
                pilgrim:get_up()
            end
        end)
    end
end)
