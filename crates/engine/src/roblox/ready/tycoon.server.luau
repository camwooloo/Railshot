-- A tycoon: players claim a plot, droppers make goods, a collector turns them into cash, and buttons buy more.
-- Tags: Claim (touch it to own the plot), Dropper (Worth 1, Every 1.5 seconds), Collector, Button (Price, and its name is what things wait for).
-- Conveyor is a belt that carries goods along (Speed 9 studs a second, Turn in degrees if it should not run to the front of the part).
-- Everything with the attribute After ("Name of a button") appears when that button was bought. With several plots, each thing has the attribute Plot (1, 2, ...).
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local Tags = game:GetService("CollectionService")

local message = Storage:FindFirstChild("Message") or Instance.new("RemoteEvent")
message.Name = "Message"
message.Parent = Storage

local function cash(player)
	local stats = player:FindFirstChild("leaderstats")
	if not stats then
		stats = Instance.new("Folder")
		stats.Name = "leaderstats"
		stats.Parent = player
	end
	local value = stats:FindFirstChild("Cash")
	if not value then
		value = Instance.new("IntValue")
		value.Name = "Cash"
		value.Parent = stats
	end
	return value
end
Players.PlayerAdded:Connect(cash)
for _, player in Players:GetPlayers() do
	cash(player)
end

local function player_of(hit)
	local body = hit:FindFirstAncestorOfClass("Model")
	return body and Players:GetPlayerFromCharacter(body)
end

-- Every plot with what belongs to it. What has to be bought first is put away until then.
local plots = {}
local function plot_of(thing)
	local number = thing:GetAttribute("Plot") or 1
	plots[number] = plots[number] or { owner = nil, later = {}, bought = {}, buttons = {} }
	return plots[number]
end
for _, tag in { "Claim", "Dropper", "Collector", "Button" } do
	for _, thing in Tags:GetTagged(tag) do
		plot_of(thing)
	end
end
for _, thing in workspace:GetDescendants() do
	local after = thing:GetAttribute("After")
	if after then
		table.insert(plot_of(thing).later, { thing = thing, after = after, parent = thing.Parent })
	end
end

local function sign(button)
	local board = Instance.new("BillboardGui")
	board.Size = UDim2.fromOffset(170, 50)
	board.StudsOffset = Vector3.new(0, 3.5, 0)
	board.MaxDistance = 70
	local words = Instance.new("TextLabel")
	words.Size = UDim2.fromScale(1, 1)
	words.BackgroundTransparency = 1
	words.TextColor3 = Color3.new(1, 1, 1)
	words.TextStrokeTransparency = 0.4
	words.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.Bold)
	words.TextSize = 18
	words.Text = `{button.Name}\n${button:GetAttribute("Price") or 0}`
	words.Parent = board
	board.Parent = button
end

local function bring(plot)
	for _, entry in plot.later do
		entry.thing.Parent = if plot.bought[entry.after] then entry.parent else nil
	end
	for button, parent in plot.buttons do
		if plot.bought[button.Name] then
			button.Parent = nil
		elseif not button:GetAttribute("After") then
			button.Parent = parent
		end
	end
end

local buttons = Tags:GetTagged("Button")
for _, button in buttons do
	local plot = plot_of(button)
	plot.buttons[button] = button.Parent
	sign(button)
	local busy = false
	button.Touched:Connect(function(hit)
		local player = player_of(hit)
		if busy or not player or plot.owner ~= player or plot.bought[button.Name] then
			return
		end
		busy = true
		local price = button:GetAttribute("Price") or 0
		local purse = cash(player)
		if purse.Value >= price then
			purse.Value -= price
			plot.bought[button.Name] = true
			local names = {}
			for name in plot.bought do
				table.insert(names, name)
			end
			-- The script saving keeps attributes that begin with Save.
			player:SetAttribute("SaveOwned", table.concat(names, "|"))
			bring(plot)
			message:FireClient(player, button.Name)
		else
			message:FireClient(player, `You need ${price - purse.Value} more`, 1)
		end
		task.wait(0.6)
		busy = false
	end)
end

for _, claim in Tags:GetTagged("Claim") do
	local plot = plot_of(claim)
	claim.Touched:Connect(function(hit)
		local player = player_of(hit)
		if not player or plot.owner then
			return
		end
		for _, other in plots do
			if other.owner == player then
				return
			end
		end
		plot.owner = player
		for name in string.gmatch(player:GetAttribute("SaveOwned") or "", "[^|]+") do
			plot.bought[name] = true
		end
		bring(plot)
		message:FireClient(player, "This plot is yours")
	end)
end

for _, collector in Tags:GetTagged("Collector") do
	local plot = plot_of(collector)
	collector.Touched:Connect(function(hit)
		local worth = hit:GetAttribute("Goods")
		if worth then
			hit:Destroy()
			if plot.owner then
				cash(plot.owner).Value += worth
			end
		end
	end)
end

for _, belt in Tags:GetTagged("Conveyor") do
	local way = belt.CFrame * CFrame.Angles(0, math.rad(belt:GetAttribute("Turn") or 0), 0)
	belt.AssemblyLinearVelocity = way.LookVector * (belt:GetAttribute("Speed") or 9)
end

local function drop(dropper)
	local plot = plot_of(dropper)
	while true do
		task.wait(dropper:GetAttribute("Every") or 1.5)
		if plot.owner and dropper:IsDescendantOf(workspace) then
			local goods = Instance.new("Part")
			goods.Size = Vector3.new(1.2, 1.2, 1.2)
			goods.Color = dropper:GetAttribute("Color") or Color3.fromRGB(255, 190, 80)
			goods.Material = Enum.Material.Neon
			goods.CFrame = dropper.CFrame * CFrame.new(0, -dropper.Size.Y / 2 - 1, 0)
			goods:SetAttribute("Goods", dropper:GetAttribute("Worth") or 1)
			goods.Parent = workspace
			game:GetService("Debris"):AddItem(goods, 20)
		end
	end
end
for _, dropper in Tags:GetTagged("Dropper") do
	task.spawn(drop, dropper)
end

Players.PlayerRemoving:Connect(function(player)
	for _, plot in plots do
		if plot.owner == player then
			plot.owner = nil
			table.clear(plot.bought)
			bring(plot)
		end
	end
end)
for _, plot in plots do
	bring(plot)
end
