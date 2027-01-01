-- Hold Shift to run. The view widens a little while running.
-- Attributes of the player, if something else is wished: RunSpeed (26 studs a second).
local Players = game:GetService("Players")
local TweenService = game:GetService("TweenService")
local Keys = game:GetService("UserInputService")
local player = Players.LocalPlayer

local walk = game:GetService("StarterPlayer").CharacterWalkSpeed
local function run(on)
	local human = player.Character and player.Character:FindFirstChildOfClass("Humanoid")
	if human then
		human.WalkSpeed = if on then player:GetAttribute("RunSpeed") or 26 else walk
		TweenService:Create(workspace.CurrentCamera, TweenInfo.new(0.25), { FieldOfView = if on then 78 else 70 }):Play()
	end
end
Keys.InputBegan:Connect(function(input, taken)
	if not taken and input.KeyCode == Enum.KeyCode.LeftShift then
		run(true)
	end
end)
Keys.InputEnded:Connect(function(input)
	if input.KeyCode == Enum.KeyCode.LeftShift then
		run(false)
	end
end)
