-- Dangers and healing: the tag Hazard hurts who touches it, such as lava and spikes, and the tag Heart gives health back.
-- Attributes of a Hazard: Damage (100, which is fatal. Less hurts again every half second). Of a Heart: Heal (40), Back (20 seconds).
local Players = game:GetService("Players")
local Tags = game:GetService("CollectionService")

local function each_part(thing, f)
	if thing:IsA("BasePart") then
		f(thing)
	end
	for _, part in thing:GetDescendants() do
		if part:IsA("BasePart") then
			f(part)
		end
	end
end

local function human_of(hit)
	local body = hit:FindFirstAncestorOfClass("Model")
	return body and body:FindFirstChildOfClass("Humanoid")
end

local last = setmetatable({}, { __mode = "k" })
local function hazard(thing)
	local damage = thing:GetAttribute("Damage") or 100
	local inside = {}
	each_part(thing, function(part)
		part.Touched:Connect(function(hit)
			local human = human_of(hit)
			if not human or human.Health <= 0 then
				return
			end
			inside[human] = (inside[human] or 0) + 1
			if inside[human] > 1 then
				return
			end
			while inside[human] and human.Health > 0 do
				if os.clock() - (last[human] or 0) >= 0.45 then
					last[human] = os.clock()
					human:TakeDamage(damage)
				end
				task.wait(0.5)
			end
			inside[human] = nil
		end)
		part.TouchEnded:Connect(function(hit)
			local human = human_of(hit)
			if human and inside[human] then
				inside[human] = if inside[human] > 1 then inside[human] - 1 else nil
			end
		end)
	end)
end

local function heart(thing)
	local there = true
	local looks = {}
	each_part(thing, function(part)
		part.CanCollide = false
		looks[part] = part.Transparency
	end)
	each_part(thing, function(part)
		part.Touched:Connect(function(hit)
			local human = human_of(hit)
			if there and human and human.Health > 0 and human.Health < human.MaxHealth and Players:GetPlayerFromCharacter(human.Parent) then
				there = false
				human.Health += thing:GetAttribute("Heal") or 40
				for other in looks do
					other.Transparency = 1
				end
				task.wait(thing:GetAttribute("Back") or 20)
				for other, before in looks do
					other.Transparency = before
				end
				there = true
			end
		end)
	end)
end

for tag, prepare in { Hazard = hazard, Heart = heart } do
	for _, thing in Tags:GetTagged(tag) do
		prepare(thing)
	end
	Tags:GetInstanceAddedSignal(tag):Connect(prepare)
end
