-- Moving platforms: everything with the tag Mover goes to and fro and carries whoever stands on it.
-- Attributes: To (a Vector3 in studs from its place, 0, 12, 0), Seconds (4, for one way), Wait (0.5), Shift (0 to 1, where in its way it begins).
-- It is moved by physics and not by its CFrame, because only then players go along on Roblox.
local Tags = game:GetService("CollectionService")

local function prepare(thing)
	local root = if thing:IsA("BasePart") then thing else thing:FindFirstChildWhichIsA("BasePart", true)
	if not root then
		return
	end
	local home = root.Position
	local to = thing:GetAttribute("To") or Vector3.new(0, 12, 0)
	local seconds, wait = thing:GetAttribute("Seconds") or 4, thing:GetAttribute("Wait") or 0.5
	local shift = thing:GetAttribute("Shift") or 0

	local middle = Instance.new("Attachment")
	middle.Parent = root
	local pull = Instance.new("AlignPosition")
	pull.Mode = Enum.PositionAlignmentMode.OneAttachment
	pull.Attachment0 = middle
	pull.MaxForce = math.huge
	pull.Responsiveness = 200
	pull.MaxVelocity = to.Magnitude / seconds
	pull.Position = home
	pull.Parent = root
	local hold = Instance.new("AlignOrientation")
	hold.Mode = Enum.OrientationAlignmentMode.OneAttachment
	hold.Attachment0 = middle
	hold.CFrame = root.CFrame.Rotation
	hold.RigidityEnabled = true
	hold.Parent = root
	-- A model moves as one piece.
	for _, part in thing:GetDescendants() do
		if part:IsA("BasePart") and part ~= root then
			local weld = Instance.new("WeldConstraint")
			weld.Part0, weld.Part1 = root, part
			weld.Parent = part
			part.Anchored = false
		end
	end
	root.Anchored = false
	root:SetNetworkOwner(nil)

	task.wait(shift * 2 * (seconds + wait))
	while thing.Parent do
		pull.Position = home + to
		task.wait(seconds + wait)
		pull.Position = home
		task.wait(seconds + wait)
	end
end

for _, thing in Tags:GetTagged("Mover") do
	task.spawn(prepare, thing)
end
Tags:GetInstanceAddedSignal("Mover"):Connect(prepare)
