-- Saves the points on the leaderboard for every player, and every attribute of a player whose name begins with Save.
-- Nothing to set. It works once the game is published, and in Roblox Studio with "Enable Studio Access to API Services" in Game Settings, Security.
local Players = game:GetService("Players")
local store = game:GetService("DataStoreService"):GetDataStore("PlayerData")

-- Only who was loaded is saved. Otherwise a bad moment of Roblox's servers would wipe out what somebody had.
local loaded = {}

local function try(f)
	for attempt = 1, 4 do
		local fine, result = pcall(f)
		if fine then
			return true, result
		end
		warn("saving:", result)
		task.wait(attempt * 2)
	end
	return false
end

local function load(player)
	local fine, data = try(function()
		return store:GetAsync("player_" .. player.UserId)
	end)
	if not fine or not player.Parent then
		return
	end
	if data then
		local stats = player:FindFirstChild("leaderstats")
		if not stats then
			stats = Instance.new("Folder")
			stats.Name = "leaderstats"
			stats.Parent = player
		end
		for name, amount in data.stats or {} do
			local value = stats:FindFirstChild(name)
			if not value then
				value = Instance.new(if type(amount) == "string" then "StringValue" elseif amount % 1 == 0 then "IntValue" else "NumberValue")
				value.Name = name
				value.Value = amount
				value.Parent = stats
			elseif type(amount) == "number" then
				value.Value += amount
			end
		end
		for name, amount in data.attributes or {} do
			player:SetAttribute(name, amount)
		end
	end
	loaded[player] = true
	player:SetAttribute("Loaded", true)
end

local function save(player)
	if not loaded[player] then
		return
	end
	local data = { stats = {}, attributes = {} }
	local stats = player:FindFirstChild("leaderstats")
	for _, value in if stats then stats:GetChildren() else {} do
		data.stats[value.Name] = value.Value
	end
	for name, amount in player:GetAttributes() do
		if string.sub(name, 1, 4) == "Save" then
			data.attributes[name] = amount
		end
	end
	try(function()
		store:SetAsync("player_" .. player.UserId, data)
	end)
end

Players.PlayerAdded:Connect(load)
for _, player in Players:GetPlayers() do
	task.spawn(load, player)
end
Players.PlayerRemoving:Connect(function(player)
	save(player)
	loaded[player] = nil
end)
game:BindToClose(function()
	for _, player in Players:GetPlayers() do
		task.spawn(save, player)
	end
	task.wait(3)
end)
while task.wait(90) do
	for player in loaded do
		task.spawn(save, player)
	end
end
