-- A clean display at the left edge with everything on the player's leaderboard, which jumps a little when something changes.
-- Nothing to set. It shows whatever lies in the folder leaderstats of the player.
local Players = game:GetService("Players")
local TweenService = game:GetService("TweenService")
local player = Players.LocalPlayer

local screen = Instance.new("ScreenGui")
screen.Name = "Hud"
screen.ResetOnSpawn = false
local list = Instance.new("Frame")
list.BackgroundTransparency = 1
list.AnchorPoint = Vector2.new(0, 0.5)
list.Position = UDim2.new(0, 18, 0.5, 0)
list.Size = UDim2.fromOffset(190, 300)
list.Parent = screen
local layout = Instance.new("UIListLayout")
layout.Padding = UDim.new(0, 10)
layout.VerticalAlignment = Enum.VerticalAlignment.Center
layout.SortOrder = Enum.SortOrder.LayoutOrder
layout.Parent = list
screen.Parent = player:WaitForChild("PlayerGui")

local function words(number)
	if type(number) ~= "number" then
		return tostring(number)
	end
	for _, size in { { 1e9, "B" }, { 1e6, "M" }, { 1e4, "K", 1e3 } } do
		if number >= size[1] then
			return string.format("%.1f%s", number / (size[3] or size[1]), size[2])
		end
	end
	return tostring(math.floor(number))
end

local colors = { Coins = Color3.fromRGB(255, 200, 70), Cash = Color3.fromRGB(110, 220, 130), Wins = Color3.fromRGB(255, 140, 80), Stage = Color3.fromRGB(110, 180, 255) }
local function show(value)
	local row = Instance.new("Frame")
	row.Name = value.Name
	row.Size = UDim2.fromOffset(170, 52)
	row.BackgroundColor3 = Color3.fromRGB(18, 20, 26)
	row.BackgroundTransparency = 0.25
	local corner = Instance.new("UICorner")
	corner.CornerRadius = UDim.new(0, 16)
	corner.Parent = row
	local dot = Instance.new("Frame")
	dot.Size = UDim2.fromOffset(26, 26)
	dot.Position = UDim2.new(0, 14, 0.5, -13)
	dot.BackgroundColor3 = colors[value.Name] or Color3.fromRGB(190, 150, 255)
	local round = Instance.new("UICorner")
	round.CornerRadius = UDim.new(1, 0)
	round.Parent = dot
	dot.Parent = row
	local number = Instance.new("TextLabel")
	number.BackgroundTransparency = 1
	number.Position = UDim2.fromOffset(52, 4)
	number.Size = UDim2.new(1, -60, 0, 28)
	number.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.Bold)
	number.TextSize = 22
	number.TextColor3 = Color3.new(1, 1, 1)
	number.TextXAlignment = Enum.TextXAlignment.Left
	number.Text = words(value.Value)
	number.Parent = row
	local name = Instance.new("TextLabel")
	name.BackgroundTransparency = 1
	name.Position = UDim2.fromOffset(52, 29)
	name.Size = UDim2.new(1, -60, 0, 16)
	name.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json")
	name.TextSize = 13
	name.TextColor3 = Color3.fromRGB(190, 195, 205)
	name.TextXAlignment = Enum.TextXAlignment.Left
	name.Text = value.Name
	name.Parent = row
	row.Parent = list
	value.Changed:Connect(function(new)
		number.Text = words(new)
		dot.Size, dot.Position = UDim2.fromOffset(36, 36), UDim2.new(0, 9, 0.5, -18)
		TweenService:Create(dot, TweenInfo.new(0.35, Enum.EasingStyle.Back), { Size = UDim2.fromOffset(26, 26), Position = UDim2.new(0, 14, 0.5, -13) }):Play()
	end)
end

local stats = player:WaitForChild("leaderstats", 30)
if stats then
	for _, value in stats:GetChildren() do
		show(value)
	end
	stats.ChildAdded:Connect(show)
end
