-- Shows short messages in the middle of the screen. Other scripts send them with the RemoteEvent Message in ReplicatedStorage.
-- From the server: game.ReplicatedStorage.Message:FireClient(player, "Well done", 3) or :FireAllClients("The round begins"). The number is seconds.
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local TweenService = game:GetService("TweenService")

local screen = Instance.new("ScreenGui")
screen.Name = "Messages"
screen.ResetOnSpawn = false
screen.DisplayOrder = 10
local label = Instance.new("TextLabel")
label.AnchorPoint = Vector2.new(0.5, 0.5)
label.Position = UDim2.fromScale(0.5, 0.2)
label.Size = UDim2.fromOffset(0, 54)
label.AutomaticSize = Enum.AutomaticSize.X
label.BackgroundColor3 = Color3.fromRGB(18, 20, 26)
label.BackgroundTransparency = 1
label.TextTransparency = 1
label.TextColor3 = Color3.new(1, 1, 1)
label.FontFace = Font.new("rbxasset://fonts/families/GothamSSm.json", Enum.FontWeight.Bold)
label.TextSize = 26
label.Text = ""
label.Parent = screen
local corner = Instance.new("UICorner")
corner.CornerRadius = UDim.new(0, 16)
corner.Parent = label
local space = Instance.new("UIPadding")
space.PaddingLeft, space.PaddingRight = UDim.new(0, 26), UDim.new(0, 26)
space.Parent = label
screen.Parent = Players.LocalPlayer:WaitForChild("PlayerGui")

local number = 0
Storage:WaitForChild("Message").OnClientEvent:Connect(function(words, seconds)
	number += 1
	local mine = number
	label.Text = tostring(words)
	TweenService:Create(label, TweenInfo.new(0.2), { BackgroundTransparency = 0.25, TextTransparency = 0 }):Play()
	task.wait(seconds or 2)
	if number == mine then
		TweenService:Create(label, TweenInfo.new(0.4), { BackgroundTransparency = 1, TextTransparency = 1 }):Play()
	end
end)
