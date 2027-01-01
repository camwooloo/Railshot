-- Doors and keys: a Door slides away when a player comes near, and may need a Key that lies somewhere else.
-- Attributes of a Door: Key (the name of the key it needs), To (a Vector3, how far it slides, 0, 10, 0), Near (9 studs), Stays (true: never closes again). Of a Key: Key ("key").
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local Tags = game:GetService("CollectionService")
local TweenService = game:GetService("TweenService")

local message = Storage:FindFirstChild("Message") or Instance.new("RemoteEvent")
message.Name = "Message"
message.Parent = Storage

local function key(thing)
	local function listen(part)
		if part:IsA("BasePart") then
			part.CanCollide = false
			part.Touched:Connect(function(hit)
				local body = hit:FindFirstAncestorOfClass("Model")
				local player = body and Players:GetPlayerFromCharacter(body)
				local name = thing:GetAttribute("Key") or "key"
				-- It stays there for the others, because everybody needs one of their own.
				if player and not player:GetAttribute("Key_" .. name) then
					player:SetAttribute("Key_" .. name, true)
					message:FireClient(player, `You found the {name}`)
				end
			end)
		end
	end
	listen(thing)
	for _, part in thing:GetDescendants() do
		listen(part)
	end
end

local function door(thing)
	local home = thing:GetPivot()
	local to = thing:GetAttribute("To") or Vector3.new(0, 10, 0)
	local near, needs = thing:GetAttribute("Near") or 9, thing:GetAttribute("Key")
	local open = Instance.new("NumberValue")
	open.Changed:Connect(function(part)
		thing:PivotTo(home + to * part)
	end)
	local told = {}
	local goal = 0
	while thing.Parent do
		local wanted = 0
		for _, player in Players:GetPlayers() do
			local away = player:DistanceFromCharacter(home.Position)
			if player.Character and away > 0 and away < near then
				if not needs or player:GetAttribute("Key_" .. needs) then
					wanted = 1
				elseif os.clock() - (told[player] or -10) > 5 then
					told[player] = os.clock()
					message:FireClient(player, `This needs the {needs}`)
				end
			end
		end
		if goal == 1 and thing:GetAttribute("Stays") then
			wanted = 1
		end
		if wanted ~= goal then
			goal = wanted
			TweenService:Create(open, TweenInfo.new(0.6), { Value = goal }):Play()
		end
		task.wait(0.15)
	end
end

for _, thing in Tags:GetTagged("Key") do
	key(thing)
end
for _, thing in Tags:GetTagged("Door") do
	task.spawn(door, thing)
end
