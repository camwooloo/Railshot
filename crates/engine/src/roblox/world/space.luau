-- Parts, bodies and everything that moves. Every part in the Workspace is an object of Railshot, in metres instead of studs.
local host, T, W = host, types, world
local STATE, METHODS, EVENTS, GET, SET, MADE, AFTER = W.STATE, W.METHODS, W.EVENTS, W.GET, W.SET, W.MADE, W.AFTER
local get, event, fire, tell, once = W.get, W.event, W.fire, W.tell, W.once
local V = vector.create
local born = os.time()
local STUDS = 3
local UP = V(0, 1, 0)

local looks, poses = {}, {} -- What has to be told to the engine at the end of the step.
local objects = {} -- The instance that an object of the engine belongs to.
local joined = true -- Joints have changed.
local ghosts = {} -- Parts that nobody bumps into, but that can be touched.
local moved_by_script = {}
local loose_parts = {} -- Parts that fall and roll by themselves.
local now_moving = true -- False while something is moved by a constraint and not by a script.

local function inner_of(s)
	return T.inner(s.props.CFrame or T.CFrame.identity)
end
local function size_of(s)
	return s.props.Size or V(4, 1, 2)
end
local function visual(s)
	for _, k in s.kids do
		local c = STATE[k].class
		if c.is.DataModelMesh then
			return STATE[k]
		end
	end
	return nil
end

-- The engine's shape for a part, with its size and how it lies in the part.
local function shape(i, s)
	local c, size = s.class.name, size_of(s)
	local kind = "box"
	local form = get(i, "Shape")
	form = form and form.Name
	local mesh = visual(s)
	local scale = V(1, 1, 1)
	if mesh then
		scale = mesh.props.Scale or scale
		local m = mesh.class.name
		local of = if m == "SpecialMesh" then (mesh.props.MeshType and mesh.props.MeshType.Name or "Head") else m
		if of == "Sphere" then
			kind = "sphere"
		elseif of == "Head" then
			return "cylinder", V(size.z * scale.x, size.y * scale.y, size.z * scale.z), false
		elseif of == "Cylinder" or of == "CylinderMesh" then
			form = "Cylinder"
		elseif of == "Wedge" then
			kind = "wedge"
		end
	end
	if c == "WedgePart" or form == "Wedge" or c == "CornerWedgePart" or form == "CornerWedge" then
		kind = "wedge"
	elseif form == "Ball" and kind == "box" then
		local d = math.min(size.x, size.y, size.z)
		return "sphere", V(d, d, d), false
	elseif form == "Cylinder" and kind == "box" then
		local d = math.min(size.y, size.z)
		return "cylinder", V(d, size.x, d) * scale, true
	end
	return kind, size * scale, false
end
local function directions(s, lying)
	local f = inner_of(s)
	if lying then
		-- A cylinder of Roblox lies along X, and one of the engine stands along Y.
		return f.p / STUDS, -f.u, f.r, f.b
	end
	return f.p / STUDS, f.r, f.u, f.b
end
local effects = { Fire = "campfire", Smoke = "smoke-column", Sparkles = "coin-sparkle" }
local function describe(i, s)
	local kind, size, lying = shape(i, s)
	s.lying = lying
	local p, r, u, b = directions(s, lying)
	local color = get(i, "Color")
	local m = get(i, "Material")
	local light, effect
	for _, k in s.kids do
		local ks = STATE[k]
		if ks.class.is.Light and get(k, "Enabled") ~= false then
			local c = get(k, "Color")
			light = { spot = ks.class.name ~= "PointLight", color = { c.R, c.G, c.B }, strength = (get(k, "Brightness") or 1) ^ 2 * 6, range = (get(k, "Range") or 8) / STUDS, angle = get(k, "Angle") or 60 }
		elseif (effects[ks.class.name] or ks.class.name == "ParticleEmitter") and get(k, "Enabled") ~= false then
			effect = effects[ks.class.name] or "fireflies"
		end
	end
	return {
		name = s.name, shape = kind, size = vector.max(size / STUDS, V(0.01, 0.01, 0.01)), at = p, r = r, u = u, b = b,
		color = { color.R, color.G, color.B }, material = m and m.Name or "Plastic", visible = (get(i, "Transparency") or 0) < 0.95 and not s.veiled,
		solid = get(i, "CanCollide") ~= false and not s.soft, dynamic = s.loose == true, light = light, effect = effect,
	}
end

local function look(i, s)
	if s.live and s.inspace then
		looks[i] = true
	end
end
local function pose(i, s)
	if s.inspace then
		poses[i] = true
	end
end

-- Bodies: parts that joints hold together move as one.

local function gather()
	joined = false
	local links = {}
	local function link(a, b)
		if a and b and STATE[a].inspace and STATE[b].inspace then
			links[a] = links[a] or {}
			links[b] = links[b] or {}
			table.insert(links[a], b)
			table.insert(links[b], a)
		end
	end
	local all = {}
	W.each(W.space, function(i)
		local c = STATE[i].class
		if c.is.BasePart and not c.is.Terrain then
			table.insert(all, i)
		elseif (c.is.JointInstance or c.is.WeldConstraint or c.is.RigidConstraint) and get(i, "Enabled") ~= false then
			if c.is.RigidConstraint then
				local a, b = get(i, "Attachment0"), get(i, "Attachment1")
				link(a and STATE[a].parent, b and STATE[b].parent)
			else
				link(STATE[i].props.Part0, STATE[i].props.Part1)
			end
		end
	end)
	local seen = {}
	for _, i in all do
		if seen[i] then
			continue
		end
		seen[i] = true
		local group = { i }
		local at = 1
		while group[at] do
			for _, o in links[group[at]] or {} do
				if not seen[o] then
					seen[o] = true
					table.insert(group, o)
				end
			end
			at += 1
		end
		local root, held, most = i, false, -1
		for _, p in group do
			local s = STATE[p]
			local big = size_of(s)
			local weight = big.x * big.y * big.z + (if s.name == "HumanoidRootPart" then 1e9 else 0)
			if get(p, "Anchored") then
				weight += 1e12
				held = true
			end
			if weight > most then
				root, most = p, weight
			end
		end
		local base = inner_of(STATE[root])
		local from = T.cf(base.p, base.r, base.u, base.b):Inverse()
		-- Somebody with a Humanoid is moved by it, and what a constraint pushes by that.
		local model = STATE[root].parent
		local walks = model and STATE[model].class.is.Model and model:FindFirstChildOfClass("Humanoid") ~= nil
		for _, p in group do
			local s = STATE[p]
			s.body = { root = root, parts = group, held = held, walks = walks }
			s.off = if p == root then nil else from * (s.props.CFrame or T.CFrame.identity)
			local loose = p == root and not held and not walks and p ~= W.root and not (W.character and W.inside(p, W.character))
			local soft = p ~= root and not held or W.character ~= nil and W.inside(p, W.character)
			if s.loose ~= loose or s.soft ~= soft then
				s.loose, s.soft = loose, soft
				loose_parts[p] = loose or nil
				look(p, s)
			end
		end
	end
end
W.regroup = function() joined = true end

-- Put a part somewhere, and everything that hangs on it.
local function place(i, s, f, quiet)
	if T.typeof(f) ~= "CFrame" then
		error(`Unable to assign property CFrame. CoordinateFrame expected, got {T.typeof(f)}`, 4)
	end
	if joined and s.inspace then
		gather()
	end
	local body = s.inspace and s.body
	if i == W.root and not quiet then
		W.carry_player(f)
		return
	end
	if body and #body.parts > 1 then
		local by = f * (s.props.CFrame or T.CFrame.identity):Inverse()
		for _, p in body.parts do
			local o = STATE[p]
			o.props.CFrame = if p == i then f else by * (o.props.CFrame or T.CFrame.identity)
			pose(p, o)
		end
	else
		s.props.CFrame = f
		pose(i, s)
	end
	if get(i, "Anchored") and now_moving then
		moved_by_script[i] = true
	end
	if s.signals["~CFrame"] then fire(s.signals["~CFrame"]) end
	if s.signals["~Position"] then fire(s.signals["~Position"]) end
end

-- Belts: anchored parts with a velocity carry along what lies on them.
local belts = setmetatable({}, { __mode = "k" })
local function degrees(f)
	local x, y, z = f:ToOrientation()
	return V(math.deg(x), math.deg(y), math.deg(z))
end
GET.BasePart = {
	CFrame = function(_, s) return s.props.CFrame or T.CFrame.identity end,
	Position = function(_, s) return inner_of(s).p end,
	Orientation = function(_, s) return degrees(s.props.CFrame or T.CFrame.identity) end,
	Rotation = function(_, s) return degrees(s.props.CFrame or T.CFrame.identity) end,
	AssemblyLinearVelocity = function(i, s)
		if belts[i] then
			return belts[i] * STUDS
		end
		if i == W.root or s.parent and s.parent == W.character then
			return host.player().velocity * STUDS
		end
		local id = s.body and STATE[s.body.root].id
		return id and host.velocity(id) * STUDS or V(0, 0, 0)
	end,
	AssemblyAngularVelocity = function(_, s)
		local id = s.body and STATE[s.body.root].id
		return if id then select(2, host.velocity(id)) else V(0, 0, 0)
	end,
	AssemblyRootPart = function(i, s) return s.body and s.body.root or i end,
	AssemblyMass = function(i, s)
		local m = 0
		for _, p in s.body and s.body.parts or { i } do
			m += p:GetMass()
		end
		return m
	end,
	AssemblyCenterOfMass = function(i) return i.Position end,
	Mass = function(i) return i:GetMass() end,
	BrickColor = function(i) return T.BrickColor.new(get(i, "Color")) end,
	ExtentsSize = function(i) return i.Size end,
	ExtentsCFrame = function(i) return i.CFrame end,
}
GET.BasePart.Velocity = GET.BasePart.AssemblyLinearVelocity
GET.BasePart.RotVelocity = GET.BasePart.AssemblyAngularVelocity
GET.BasePart.brickColor = GET.BasePart.BrickColor
local function launch(i, s, v)
	if T.typeof(v) ~= "Vector3" then
		error("Unable to assign property AssemblyLinearVelocity. Vector3 expected", 4)
	end
	if i == W.root or s.parent and s.parent == W.character then
		host.player_launch(v / STUDS)
		return
	end
	W.flush()
	if get(i, "Anchored") then
		belts[i] = if vector.magnitude(v) > 0.01 then v / STUDS else nil
		return
	end
	local id = s.body and STATE[s.body.root].id
	if id then
		host.set_velocity(id, v / STUDS, nil)
	end
end
local function turn_speed(_, s, v)
	W.flush()
	local id = s.body and STATE[s.body.root].id
	if id then
		host.set_velocity(id, nil, v)
	end
end
SET.BasePart = {
	CFrame = function(i, s, v) place(i, s, v) end,
	Position = function(i, s, v)
		if T.typeof(v) ~= "Vector3" then
			error(`Unable to assign property Position. Vector3 expected, got {T.typeof(v)}`, 4)
		end
		local f = inner_of(s)
		place(i, s, T.cf(v, f.r, f.u, f.b))
	end,
	Orientation = function(i, s, v)
		place(i, s, T.CFrame.new(inner_of(s).p) * T.CFrame.fromOrientation(math.rad(v.x), math.rad(v.y), math.rad(v.z)))
	end,
	AssemblyLinearVelocity = launch, Velocity = launch, AssemblyAngularVelocity = turn_speed, RotVelocity = turn_speed,
	BrickColor = function(i, s, v)
		if T.typeof(v) == "string" then
			v = T.BrickColor.new(v)
		end
		W.set(i, "Color", v.Color)
	end,
}
SET.BasePart.Rotation = SET.BasePart.Orientation
SET.BasePart.brickColor = SET.BasePart.BrickColor
local function seen(i, s) look(i, s) end
AFTER.BasePart = { Size = seen, Color = seen, Material = seen, Transparency = seen, CanCollide = seen, Shape = seen, Anchored = function(i, s)
	joined = true
	look(i, s)
end }
local function parent_seen(_, s)
	if s.parent and STATE[s.parent].class.is.BasePart then
		look(s.parent, STATE[s.parent])
	end
end
for _, c in { "Light", "Fire", "Smoke", "Sparkles", "ParticleEmitter", "DataModelMesh" } do
	AFTER[c] = { ["*"] = parent_seen }
end
for _, c in { "JointInstance", "WeldConstraint", "RigidConstraint" } do
	AFTER[c] = { ["*"] = function() joined = true end }
end
-- Scripts can turn the joints of a body with Transform. The parts follow at the end of the step.
local bent = {}
GET.Motor6D = { Transform = function(_, s) return s.props.Transform or T.CFrame.identity end }
AFTER.Motor6D = { Transform = function(i) bent[i] = true end }
local bodies = {} -- Those that were bent in the last step.
local function bend()
	local now = {}
	for j in bent do
		local s = STATE[j]
		local a = s.live and s.props.Part0
		local m = a and STATE[a].parent
		if m then
			now[m] = true
		end
	end
	table.clear(bent)
	for m in bodies do
		if not now[m] then
			STATE[m].bent = nil
		end
	end
	bodies = now
	for m in now do
		local hang = {}
		W.each(m, function(j)
			local s = STATE[j]
			if s.class.name == "Motor6D" and s.props.Part0 and s.props.Part1 then
				hang[s.props.Part0] = hang[s.props.Part0] or {}
				table.insert(hang[s.props.Part0], j)
			end
		end)
		STATE[m].bent = true
		local todo = { W.child(m, "HumanoidRootPart") or STATE[m].props.PrimaryPart }
		local seen_ = {}
		while #todo > 0 do
			local a = table.remove(todo)
			if seen_[a] then
				continue
			end
			seen_[a] = true
			for _, j in hang[a] or {} do
				local b = STATE[j].props.Part1
				if not seen_[b] then
					STATE[b].props.CFrame = (STATE[a].props.CFrame or T.CFrame.identity) * (get(j, "C0") or T.CFrame.identity) * get(j, "Transform") * (get(j, "C1") or T.CFrame.identity):Inverse()
					pose(b, STATE[b])
					table.insert(todo, b)
				end
			end
		end
	end
	if W.character then
		W.bent_player(STATE[W.character].bent == true)
	end
end
-- Roblox's own animations put every joint of a body back before each step, wherever an Animator is.
table.insert(W.early, function()
	for m in bodies do
		local human = m:FindFirstChildOfClass("Humanoid")
		if human and human:FindFirstChildOfClass("Animator") then
			W.each(m, function(j)
				local s = STATE[j]
				if s.class.name == "Motor6D" then
					s.props.Transform = T.CFrame.identity
				end
			end)
		end
	end
end)
EVENTS.BasePart = { "Touched", "TouchEnded", "LocalSimulationTouched" }
METHODS.BasePart = {
	GetMass = function(i)
		local v = size_of(STATE[i])
		return v.x * v.y * v.z * 0.7
	end,
	ApplyImpulse = function(i, v)
		local s = STATE[i]
		if i == W.root or s.parent == W.character then
			host.player_launch(host.player().velocity + v / math.max(i.AssemblyMass, 1) / STUDS)
			return
		end
		i.AssemblyLinearVelocity += v / math.max(i.AssemblyMass, 0.01)
	end,
	ApplyImpulseAtPosition = function(i, v) i:ApplyImpulse(v) end,
	ApplyAngularImpulse = function(i, v) i.AssemblyAngularVelocity += v / math.max(i.AssemblyMass, 0.01) end,
	GetTouchingParts = function(i) return W.space:GetPartsInPart(i) end,
	GetConnectedParts = function(i) return STATE[i].body and table.clone(STATE[i].body.parts) or { i } end,
	GetRootPart = function(i) return i.AssemblyRootPart end,
	SetNetworkOwner = function() end, SetNetworkOwnershipAuto = function() end, GetNetworkOwner = function() return nil end, CanSetNetworkOwnership = function() return true end,
	BreakJoints = function(i)
		W.each(W.space, function(j)
			local s = STATE[j]
			if s.class.is.JointInstance and (s.props.Part0 == i or s.props.Part1 == i) then
				W.destroy(j)
			end
		end)
	end,
	MakeJoints = function() end,
	GetVelocityAtPosition = function(i) return i.AssemblyLinearVelocity end,
	GetClosestPointOnSurface = function(i, p)
		local f, h = i.CFrame, i.Size / 2
		return f * vector.clamp(f:PointToObjectSpace(p), -h, h)
	end,
}

-- Models move by their pivot.
GET.Model = { WorldPivot = function(i) return i:GetPivot() end }
local function box_of(i)
	local low, high
	local function take(p)
		local s = STATE[p]
		if s.class.is.BasePart and not s.class.is.Terrain then
			local f, h = inner_of(s), size_of(s) / 2
			local e = vector.abs(f.r) * h.x + vector.abs(f.u) * h.y + vector.abs(f.b) * h.z
			low = if low then vector.min(low, f.p - e) else f.p - e
			high = if high then vector.max(high, f.p + e) else f.p + e
		end
	end
	take(i)
	W.each(i, take)
	return low or V(0, 0, 0), high or V(0, 0, 0)
end
W.box_of = box_of
METHODS.PVInstance = {
	GetPivot = function(i)
		local s = STATE[i]
		if s.class.is.BasePart then
			return s.props.CFrame or T.CFrame.identity
		end
		local p = s.props.PrimaryPart
		if p and not STATE[p].dead then
			return p.CFrame
		end
		if s.pivot then
			return s.pivot
		end
		local low, high = box_of(i)
		return T.CFrame.new((low + high) / 2)
	end,
	PivotTo = function(i, f)
		local s = STATE[i]
		if s.class.is.BasePart then
			place(i, s, f)
			return
		end
		if i == W.character and W.root then
			W.carry_player(f)
			return
		end
		local by = f * i:GetPivot():Inverse()
		s.pivot = f
		W.each(i, function(p)
			local o = STATE[p]
			if o.class.is.BasePart then
				o.props.CFrame = by * (o.props.CFrame or T.CFrame.identity)
				pose(p, o)
				if get(p, "Anchored") then
					moved_by_script[p] = true
				end
			end
		end)
	end,
}
METHODS.Model = {
	SetPrimaryPartCFrame = function(i, f) i:PivotTo(f) end,
	GetPrimaryPartCFrame = function(i) return i.PrimaryPart.CFrame end,
	MoveTo = function(i, p)
		local f = T.inner(i:GetPivot())
		i:PivotTo(T.cf(p, f.r, f.u, f.b))
	end,
	TranslateBy = function(i, v) i:PivotTo(i:GetPivot() + v) end,
	GetBoundingBox = function(i)
		local low, high = box_of(i)
		return T.CFrame.new((low + high) / 2), high - low
	end,
	GetExtentsSize = function(i)
		local low, high = box_of(i)
		return high - low
	end,
	GetScale = function(i) return STATE[i].scale or 1 end,
	ScaleTo = function(i, k)
		local s = STATE[i]
		local by = k / (s.scale or 1)
		s.scale = k
		local at = T.inner(i:GetPivot()).p
		W.each(i, function(p)
			local o = STATE[p]
			if o.class.is.BasePart then
				local f = inner_of(o)
				o.props.Size = size_of(o) * by
				o.props.CFrame = T.cf(at + (f.p - at) * by, f.r, f.u, f.b)
				look(p, o)
			end
		end)
	end,
	BreakJoints = function(i)
		local h = i:FindFirstChildOfClass("Humanoid")
		if h then
			h.Health = 0
		end
	end,
	MakeJoints = function() end,
}
SET.Model = { WorldPivot = function(_, s, f) s.pivot = f end }

GET.Attachment = {
	WorldCFrame = function(i, s)
		local p = s.parent
		local f = s.props.CFrame or T.CFrame.identity
		return if p and STATE[p].class.is.BasePart then p.CFrame * f else f
	end,
	WorldPosition = function(i) return i.WorldCFrame.Position end,
	Position = function(_, s) return inner_of(s).p end,
	CFrame = function(_, s) return s.props.CFrame or T.CFrame.identity end,
}
SET.Attachment = {
	Position = function(_, s, v)
		local f = inner_of(s)
		s.props.CFrame = T.cf(v, f.r, f.u, f.b)
	end,
	WorldPosition = function(i, s, v) s.props.CFrame = T.CFrame.new(if s.parent then s.parent.CFrame:PointToObjectSpace(v) else v) end,
	WorldCFrame = function(i, s, v) s.props.CFrame = if s.parent then s.parent.CFrame:ToObjectSpace(v) else v end,
	CFrame = function(_, s, v) s.props.CFrame = v end,
}

table.insert(W.entered, function(i, s)
	local c = s.class
	if c.is.BasePart and not c.is.Terrain then
		s.inspace = W.inside(i, W.space)
		joined = true
		look(i, s)
	elseif c.is.JointInstance or c.is.WeldConstraint or c.is.RigidConstraint or c.is.Humanoid then
		joined = true
	elseif c.is.Explosion then
		W.explode(i)
	elseif s.parent and STATE[s.parent].class.is.BasePart then
		parent_seen(i, s)
	end
end)
table.insert(W.left, function(i, s)
	if s.id then
		host.drop(s.id)
		objects[s.id] = nil
		s.id = nil
	end
	if s.inspace then
		s.inspace, s.body = false, nil
		joined = true
	end
	looks[i], poses[i], ghosts[i], loose_parts[i] = nil, nil, nil, nil
	if s.class.is.JointInstance or s.class.is.WeldConstraint then
		joined = true
	end
end)
-- A part that loses a light or gets a mesh looks different.
function W.kids_changed(p)
	local s = STATE[p]
	if s.class.is.BasePart then
		look(p, s)
	end
	if W.screen_changed then
		W.screen_changed(s)
	end
end

-- Tell the engine everything that has changed.
function W.flush()
	if joined then
		gather()
	end
	if next(looks) then
		local all = looks
		looks = {}
		for i in all do
			local s = STATE[i]
			if s.live and s.inspace and not s.veiled then
				local d = describe(i, s)
				if s.id then
					host.change(s.id, d)
				else
					s.id = host.make(d)
					if s.id then
						objects[s.id] = i
					end
				end
				ghosts[i] = if d.solid or s.parent == W.character then nil else true
				poses[i] = nil
			end
		end
	end
	if next(poses) then
		local all = poses
		poses = {}
		for i in all do
			local s = STATE[i]
			if s.id then
				local p, r, u, b = directions(s, s.lying)
				host.pose(s.id, p, r, u, b, s.loose == true)
			end
		end
	end
end
table.insert(W.late, function()
	bend()
	W.flush()
end)

-- What moves by itself goes back into the instances.
local function read_back()
	local low = get(W.space, "FallenPartsDestroyHeight") or -500
	local fallen = {}
	for id, p, r, u, b in host.moving() do
		local i = objects[id]
		if i then
			local s = STATE[i]
			local f = if s.lying then T.cf(p * STUDS, u, -r, b) else T.cf(p * STUDS, r, u, b)
			s.props.CFrame = f
			if s.body and #s.body.parts > 1 then
				for _, o in s.body.parts do
					local os_ = STATE[o]
					if os_.off then
						os_.props.CFrame = f * os_.off
						pose(o, os_)
					end
				end
			end
			if p.y * STUDS < low then
				table.insert(fallen, i)
			end
		end
	end
	for _, i in fallen do
		W.destroy(i)
	end
end

-- Constraints that move something to a place or at a speed.
local function at_of(a)
	return a and a.WorldCFrame
end
local function drive(dt)
	local low = W.drives
	if not low then
		return
	end
	for i in low do
		local s = STATE[i]
		local c = s.class.name
		if not s.live or get(i, "Enabled") == false then
			continue
		end
		local a0, a1 = s.props.Attachment0, s.props.Attachment1
		local part = a0 and STATE[a0].parent or s.parent
		if c == "PrismaticConstraint" or c == "HingeConstraint" then
			part = a1 and STATE[a1].parent
		end
		if not part or not STATE[part].class.is.BasePart or get(part, "Anchored") then
			continue
		end
		local b = STATE[part].body
		if b and not b.held and STATE[b.root].loose then
			-- From now on it is moved like a lift: nothing that stands on it can push it away.
			if c ~= "LinearVelocity" and c ~= "VectorForce" and c ~= "AngularVelocity" and c ~= "BodyVelocity" and c ~= "BodyForce" then
				STATE[b.root].loose = false
				loose_parts[b.root] = nil
				look(b.root, STATE[b.root])
			end
		end
		now_moving = false
		if c == "AlignPosition" or c == "BodyPosition" then
			local one = c == "BodyPosition" or get(i, "Mode").Name == "OneAttachment"
			local goal = if one then get(i, "Position") elseif a1 then at_of(a1).Position else nil
			if goal then
				local from = if a0 and c == "AlignPosition" then at_of(a0).Position else part.Position
				local way = goal - from
				local far = vector.magnitude(way)
				if far > 0.001 then
					local speed = if c == "AlignPosition" and not get(i, "RigidityEnabled") then math.min(get(i, "MaxVelocity"), far * get(i, "Responsiveness") * 0.5) else far * 10
					local step = math.min(far, speed * dt)
					place(part, STATE[part], part.CFrame + way / far * step)
				end
			end
		elseif c == "AlignOrientation" or c == "BodyGyro" then
			local goal = if c == "BodyGyro" or get(i, "Mode").Name == "OneAttachment" then get(i, "CFrame") elseif a1 then at_of(a1) else nil
			if goal then
				local f = part.CFrame
				local k = 1 - math.exp(-(get(i, "Responsiveness") or 10) * 0.5 * dt)
				place(part, STATE[part], T.CFrame.new(f.Position) * f.Rotation:Lerp(goal.Rotation, if get(i, "RigidityEnabled") then 1 else k))
			end
		elseif c == "PrismaticConstraint" and a0 and a1 then
			local f = at_of(a0)
			local now_at = f:PointToObjectSpace(at_of(a1).Position).X
			local kind = get(i, "ActuatorType").Name
			local to = if kind == "Servo" then get(i, "TargetPosition") elseif kind == "Motor" then now_at + get(i, "Velocity") else now_at
			if get(i, "LimitsEnabled") then
				to = math.clamp(to, get(i, "LowerLimit"), get(i, "UpperLimit"))
			end
			local step = (if kind == "Servo" then get(i, "Speed") else math.abs(get(i, "Velocity"))) * dt
			local by = math.clamp(to - now_at, -step, step)
			if math.abs(by) > 1e-4 then
				place(part, STATE[part], part.CFrame + f.RightVector * by)
			end
		elseif c == "HingeConstraint" and a0 and a1 then
			local kind = get(i, "ActuatorType").Name
			local f = at_of(a1)
			if kind == "Motor" then
				place(part, STATE[part], f * T.CFrame.Angles(get(i, "AngularVelocity") * dt, 0, 0) * f:Inverse() * part.CFrame)
			elseif kind == "Servo" then
				local was = s.angle or 0
				local to = math.rad(get(i, "TargetAngle"))
				local step = get(i, "AngularSpeed") * dt
				local by = math.clamp(to - was, -step, step)
				s.angle = was + by
				if math.abs(by) > 1e-5 then
					place(part, STATE[part], f * T.CFrame.Angles(by, 0, 0) * f:Inverse() * part.CFrame)
				end
			end
		elseif c == "LinearVelocity" then
			part.AssemblyLinearVelocity = get(i, "VectorVelocity")
		elseif c == "BodyVelocity" then
			part.AssemblyLinearVelocity = get(i, "Velocity")
		elseif c == "AngularVelocity" then
			part.AssemblyAngularVelocity = get(i, "AngularVelocity")
		elseif c == "VectorForce" or c == "BodyForce" then
			part.AssemblyLinearVelocity += get(i, "Force") / math.max(part.AssemblyMass, 0.01) * dt
		end
		now_moving = true
	end
end
W.drives = {}
local driven = { AlignPosition = true, AlignOrientation = true, PrismaticConstraint = true, HingeConstraint = true, LinearVelocity = true, AngularVelocity = true, VectorForce = true, BodyVelocity = true, BodyPosition = true, BodyForce = true, BodyGyro = true }
table.insert(W.entered, function(i, s)
	if driven[s.class.name] then
		W.drives[i] = true
	end
end)
table.insert(W.left, function(i) W.drives[i] = nil end)

-- Who touches what

local touching = {}
local function limb(height)
	local c = W.character
	if not c then
		return nil
	end
	local name = if height < 1.2 then "RightFoot" elseif height < 2.2 then "RightLowerLeg" elseif height > 4.4 then "Head" else "HumanoidRootPart"
	return W.child(c, name) or W.root
end
local function touch_pair(a, b, on)
	if get(a, "CanTouch") == false or get(b, "CanTouch") == false then
		return
	end
	local name = if on then "Touched" else "TouchEnded"
	tell(a, name, b)
	tell(b, name, a)
end
local function touches()
	local movers, soft = {}, {}
	for i in loose_parts do
		if STATE[i].id then
			table.insert(movers, STATE[i].id)
		end
	end
	for _, h in W.people do
		local r = h.root
		if r and STATE[r].id and h.human ~= W.human then
			table.insert(movers, STATE[r].id)
		end
	end
	for i in ghosts do
		local id = STATE[i].id
		if id and (W.heard(STATE[i].signals.Touched) or W.heard(STATE[i].signals.TouchEnded)) then
			table.insert(soft, id)
		end
	end
	local new = {}
	-- Who moves, 0 for the player, what they touch, and how high up on the player that is, in metres.
	for _, t in host.touches(movers, soft) do
		local a, b, high = t.x, t.y, t.z
		local other = objects[b]
		if other then
			new[a * 1e6 + b] = { a, b, high * STUDS }
			local way = belts[other]
			if way and a == 0 then
				once("a belt (an anchored part with AssemblyLinearVelocity) carries parts here. On Roblox it carries players too")
			elseif way and objects[a] then
				local id = STATE[STATE[objects[a]].body.root].id
				host.set_velocity(id, V(way.x, host.velocity(id).y, way.z), nil)
			end
		end
	end
	local was = touching
	touching = new
	for k, t in new do
		if not was[k] then
			local a = if t[1] == 0 then limb(t[3]) else objects[t[1]]
			local b = objects[t[2]]
			if a and b and STATE[a].live and STATE[b].live then
				t[4], t[5] = a, b
				touch_pair(a, b, true)
			end
		else
			t[4], t[5] = was[k][4], was[k][5]
		end
	end
	for k, t in was do
		if not new[k] and t[4] and t[5] and STATE[t[4]].live and STATE[t[5]].live then
			touch_pair(t[4], t[5], false)
		end
	end
end

-- Rays and zones

local function passes(params)
	if not params then
		return nil
	end
	local list = params.FilterDescendantsInstances or {}
	local include = params.FilterType and (params.FilterType.Name == "Include" or params.FilterType.Name == "Whitelist")
	return function(i)
		if get(i, "CanQuery") == false and not get(i, "CanCollide") then
			return false
		end
		if params.RespectCanCollide and not get(i, "CanCollide") then
			return false
		end
		local found = false
		for _, f in list do
			if f == i or W.inside(i, f) then
				found = true
				break
			end
		end
		return found == (include or false)
	end
end
local function cast(from, way, params)
	if T.typeof(from) ~= "Vector3" or T.typeof(way) ~= "Vector3" then
		error("Argument 1 missing or nil", 3)
	end
	W.flush()
	local far = vector.magnitude(way)
	if far == 0 then
		return nil
	end
	local ok = passes(params)
	local skip = {}
	for _ = 1, 200 do
		local id, at, normal = host.ray(from / STUDS, way / far, math.min(far, 15000) / STUDS, skip)
		if not id then
			return nil
		end
		local hit = if id == -1 then W.space.Terrain elseif id == 0 then limb((at.y - host.player().feet.y) * STUDS) else objects[id]
		if hit and (not ok or ok(hit)) then
			return hit, at * STUDS, normal
		end
		table.insert(skip, id)
	end
	return nil
end
W.cast = cast
local function around(ids, params)
	local ok = passes(params)
	local all = {}
	for _, id in ids do
		if id == 0 then
			for _, p in W.character and W.character:GetChildren() or {} do
				if STATE[p].class.is.BasePart and (not ok or ok(p)) then
					table.insert(all, p)
				end
			end
		else
			local i = objects[id]
			if i and (not ok or ok(i)) then
				table.insert(all, i)
			end
		end
		if params and params.MaxParts and params.MaxParts > 0 and #all >= params.MaxParts then
			break
		end
	end
	return all
end
METHODS.WorldRoot = {
	Raycast = function(_, from, way, params)
		local hit, at, normal = cast(from, way, params)
		if not hit then
			return nil
		end
		local r = { Instance = hit, Position = at, Normal = normal, Distance = vector.magnitude(at - from), Material = if STATE[hit].class.is.Terrain then T.Enum.Material.Grass else get(hit, "Material") }
		T.register(r, { __type = "RaycastResult" })
		return r
	end,
	Blockcast = function(i, f, _, way, params) return i:Raycast(f.Position, way, params) end,
	Spherecast = function(i, at, _, way, params) return i:Raycast(at, way, params) end,
	Shapecast = function(i, part, way, params) return i:Raycast(part.Position, way, params) end,
	GetPartBoundsInBox = function(_, f, size, params)
		W.flush()
		local c = T.inner(f)
		return around(host.around(c.p / STUDS, c.r, c.u, c.b, size / STUDS), params)
	end,
	GetPartBoundsInRadius = function(_, at, r, params)
		W.flush()
		return around(host.around(at / STUDS, nil, nil, nil, V(r, r, r) * 2 / STUDS), params)
	end,
	GetPartsInPart = function(i, part, params)
		local all = i:GetPartBoundsInBox(part.CFrame, part.Size, params)
		local at = table.find(all, part)
		if at then
			table.remove(all, at)
		end
		return all
	end,
	FindPartOnRay = function(_, ray, skip)
		local p = T.RaycastParams.new()
		p.FilterDescendantsInstances = if skip then { skip } else {}
		local hit, at, n = cast(ray.Origin, ray.Direction, p)
		return hit, at or ray.Origin + ray.Direction, n or UP
	end,
	BulkMoveTo = function(_, parts, frames)
		for n, p in parts do
			p.CFrame = frames[n]
		end
	end,
	GetServerTimeNow = function() return born + W.time() end,
	GetRealPhysicsFPS = function() return 60 end,
}
GET.Workspace = {
	Terrain = function(i) return i:FindFirstChildOfClass("Terrain") end,
	DistributedGameTime = function() return W.time() end,
}
AFTER.Workspace = { Gravity = function(_, s) host.player_set({ gravity = s.props.Gravity / STUDS }) end }
METHODS.Terrain = {}
for _, n in { "WriteVoxels", "FillBlock", "FillBall", "FillCylinder", "FillRegion", "FillWedge", "Clear", "ReplaceMaterial" } do
	METHODS.Terrain[n] = function() once(`Terrain:{n} changes the land on Roblox only`) end
end
METHODS.Terrain.GetMaterialColor = function() return T.Color3.new(0.4, 0.5, 0.3) end
METHODS.Terrain.SetMaterialColor = function() end

function W.explode(i)
	local at, r = get(i, "Position"), get(i, "BlastRadius") or 4
	host.effect("explosion", at / STUDS, math.clamp(r / 8, 0.3, 4))
	local push = (get(i, "BlastPressure") or 500000) / 500000
	local killed = {}
	for _, p in W.space:GetPartBoundsInRadius(at, r) do
		local away = p.Position - at
		local d = vector.magnitude(away)
		tell(i, "Hit", p, d)
		local m = STATE[p].parent
		local h = m and m:FindFirstChildOfClass("Humanoid")
		if h and not killed[h] then
			killed[h] = true
			if (get(i, "DestroyJointRadiusPercent") or 1) * r >= d then
				h.Health = 0
			end
		elseif STATE[p].loose and d > 0.01 then
			p.AssemblyLinearVelocity += (away / d + UP * 0.5) * push * 60
		end
	end
	W.task.delay(1, W.destroy, i)
end
EVENTS.Explosion = { "Hit" }
METHODS.ParticleEmitter = { Emit = function(i, n)
	local p = STATE[i].parent
	if p then
		local at = if STATE[p].class.is.Attachment then p.WorldPosition else p.Position
		local c = get(i, "Color")
		c = c and c.Keypoints[1].Value or T.Color3.new(1, 1, 1)
		host.burst(at / STUDS, n or 16, { c.R, c.G, c.B })
	end
end, Clear = function() end }

-- People

W.people = {}
local dead_state = T.Enum.HumanoidStateType.Dead
EVENTS.Humanoid = { "Died", "HealthChanged", "MoveToFinished", "Running", "Jumping", "FreeFalling", "Seated", "StateChanged", "Touched", "Climbing", "Swimming", "GettingUp", "FallingDown", "PlatformStanding", "Ragdoll" }
MADE.Humanoid = function(_, s)
	s.hp = 100
end
GET.Humanoid = {
	Health = function(_, s) return s.hp end,
	RootPart = function(_, s) return s.parent and W.child(s.parent, "HumanoidRootPart") end,
	MoveDirection = function(i, s)
		if i == W.human then
			local v = host.player().wish
			return v
		end
		return s.way or V(0, 0, 0)
	end,
	FloorMaterial = function(i, s)
		local on = if i == W.human then host.player().grounded else true
		if not on then
			return T.Enum.Material.Air
		end
		local r = s.parent and W.child(s.parent, "HumanoidRootPart")
		local p = T.RaycastParams.new()
		p.FilterDescendantsInstances = { s.parent }
		local hit = r and cast(r.Position, V(0, -6, 0), p)
		return if hit and not STATE[hit].class.is.Terrain then get(hit, "Material") else T.Enum.Material.Grass
	end,
	Jump = function(_, s) return s.jumps == true end,
	SeatPart = function(_, s) return s.seat end,
	WalkToPoint = function(_, s) return s.goal or V(0, 0, 0) end,
}
local function health(i, s, v)
	if T.typeof(v) ~= "number" then
		error(`Unable to assign property Health. number expected, got {T.typeof(v)}`, 4)
	end
	local most = get(i, "MaxHealth") or 100
	v = math.clamp(v, 0, most)
	if v == s.hp or s.gone then
		return
	end
	s.hp = v
	if W.context().side == "client" and i == W.human then
		once("A .client script changes Health. On Roblox the server wouldn't know of it. Do it on the server")
	end
	W.changed(i, "Health")
	tell(i, "HealthChanged", v)
	if v <= 0 then
		s.gone = true
		tell(i, "StateChanged", T.Enum.HumanoidStateType.Running, dead_state)
		tell(i, "Died")
		if i == W.human then
			W.died()
		elseif s.parent then
			local m = s.parent
			W.each(m, function(p)
				if STATE[p].class.is.JointInstance and get(i, "BreakJointsOnDeath") ~= false then
					W.destroy(p)
				end
			end)
			W.task.delay(0, function()
				for _, p in m:GetDescendants() do
					if STATE[p].class.is.BasePart then
						p.Anchored = false
						p.CanCollide = STATE[p].name ~= "HumanoidRootPart"
					end
				end
			end)
		end
	end
end
local function jump(i, s, on)
	s.jumps = on
	if on then
		if i == W.human then
			host.player_jump()
		elseif s.fall == nil then
			s.fall = math.sqrt(2 * 196.2 * (get(i, "JumpHeight") or 7.2))
		end
		tell(i, "Jumping", true)
	end
end
SET.Humanoid = {
	Health = health, Jump = jump,
	Sit = function(i, s, on)
		if not on then
			s.seat = nil
		end
	end,
	SeatPart = function() end,
	WalkToPoint = function(i, _, v) i:MoveTo(v) end,
}
local function player_moves(i, s)
	if i == W.human then
		local high = if get(i, "UseJumpPower") then (get(i, "JumpPower") or 50) ^ 2 / (2 * (get(W.space, "Gravity") or 196.2)) else get(i, "JumpHeight")
		host.player_set({ speed = get(i, "WalkSpeed") / STUDS, jump = high / STUDS, still = get(i, "PlatformStand") == true })
	end
end
AFTER.Humanoid = {
	WalkSpeed = player_moves, JumpHeight = player_moves, JumpPower = player_moves, UseJumpPower = player_moves, PlatformStand = player_moves,
	MaxHealth = function(i, s)
		if s.hp > s.props.MaxHealth then
			health(i, s, s.props.MaxHealth)
		end
		W.changed(i, "Health")
	end,
}
local function track(anim)
	local t = W.new("AnimationTrack")
	local s = STATE[t]
	s.name = anim and STATE[anim].name or "Animation"
	s.long = 1
	return t
end
METHODS.Humanoid = {
	TakeDamage = function(i, n)
		local s = STATE[i]
		if s.parent and s.parent:FindFirstChildOfClass("ForceField") then
			return
		end
		health(i, s, s.hp - n)
	end,
	MoveTo = function(i, to, part)
		local s = STATE[i]
		s.goal = to
		s.follow = part
		s.until_ = W.time() + 8
		if i == W.human then
			once("Humanoid:MoveTo on the player's own character isn't walked here")
		end
	end,
	Move = function(i, way) STATE[i].steer = if vector.magnitude(way) > 0 then T.unit(way) else nil end,
	GetState = function(i)
		if STATE[i].gone then
			return dead_state
		elseif i == W.human and not host.player().grounded then
			return T.Enum.HumanoidStateType.Freefall
		end
		return T.Enum.HumanoidStateType.Running
	end,
	ChangeState = function(i, to)
		if to and to.Name == "Jumping" then
			jump(i, STATE[i], true)
		elseif to and to.Name == "Dead" then
			i.Health = 0
		end
	end,
	SetStateEnabled = function() end, GetStateEnabled = function() return true end,
	LoadAnimation = function(_, a) return track(a) end,
	GetPlayingAnimationTracks = function() return {} end,
	GetAppliedDescription = function() return W.new("HumanoidDescription") end,
	ApplyDescription = function() end, ApplyDescriptionAsync = function() end,
	AddAccessory = function(i, a) W.move(a, STATE[i].parent) end,
	RemoveAccessories = function() end, GetAccessories = function() return {} end, BuildRigFromAttachments = function() end,
	EquipTool = function(i, t) W.equip(i, t) end,
	UnequipTools = function(i) W.equip(i, nil) end,
	GetLimb = function() return T.Enum.Limb.Unknown end,
}
METHODS.Animator = { LoadAnimation = function(_, a) return track(a) end, GetPlayingAnimationTracks = function() return {} end }
METHODS.AnimationController = METHODS.Animator
METHODS.AnimationTrack = {
	Play = function(i)
		local s = STATE[i]
		once("animations with an id of Roblox are not seen here, but their events come")
		s.on = true
		if not get(i, "Looped") then
			W.task.delay(s.long, function()
				if s.on then
					i:Stop()
				end
			end)
		end
	end,
	Stop = function(i)
		local s = STATE[i]
		if s.on then
			s.on = false
			tell(i, "Stopped")
			tell(i, "Ended")
		end
	end,
	AdjustSpeed = function() end, AdjustWeight = function() end, GetMarkerReachedSignal = function(i, n) return event(i, "!" .. n) end, GetTimeOfKeyframe = function() return 0 end,
}
GET.AnimationTrack = { IsPlaying = function(_, s) return s.on == true end, Length = function(_, s) return s.long end }
EVENTS.AnimationTrack = { "Stopped", "Ended", "DidLoop", "KeyframeReached" }

table.insert(W.entered, function(i, s)
	if s.class.is.Humanoid and s.parent and W.inside(i, W.space) then
		s.hp = math.min(s.hp, get(i, "MaxHealth") or 100)
		W.people[i] = { human = i, root = W.child(s.parent, "HumanoidRootPart"), cycle = 0 }
	end
end)
table.insert(W.left, function(i) W.people[i] = nil end)

-- People of the game walk straight to where they are sent, as on Roblox. They stand on what is below them.
local swings = { ["Left Shoulder"] = 1, ["Right Shoulder"] = -1, ["Left Hip"] = -1, ["Right Hip"] = 1 }
local function walk(h, dt)
	local i = h.human
	local s = STATE[i]
	local r = h.root
	if i == W.human or not r or s.gone or get(r, "Anchored") then
		return
	end
	local at = STATE[r].props.CFrame or T.CFrame.identity
	local p = at.Position
	local way
	if s.goal then
		local goal = if s.follow then s.follow.Position + s.goal else s.goal
		local d = V(goal.x - p.x, 0, goal.z - p.z)
		if vector.magnitude(d) < 1 then
			s.goal = nil
			tell(i, "MoveToFinished", true)
		elseif W.time() > s.until_ then
			s.goal = nil
			tell(i, "MoveToFinished", false)
		else
			way = T.unit(d)
		end
	elseif s.steer then
		way = s.steer
	end
	local ground = T.RaycastParams.new()
	ground.FilterDescendantsInstances = { s.parent }
	ground.RespectCanCollide = true
	local speed = get(i, "WalkSpeed") or 16
	local to = p
	if way then
		to += way * speed * dt
		-- A wall stops them.
		if cast(p - V(0, 1, 0), way * 1.6, ground) then
			to = p
		end
	end
	s.way = way
	local size = size_of(STATE[r]).y
	local tall = (get(i, "HipHeight") or 0) + size / 2 + (if (get(i, "HipHeight") or 0) == 0 then size else 0)
	local _, floor = cast(to, V(0, -tall - 60, 0), ground)
	local y = if floor then floor.y + tall else nil
	if s.fall then
		s.fall -= 196.2 * dt
		to += V(0, s.fall * dt, 0)
		if s.fall < 0 and y and to.y <= y then
			to, s.fall = V(to.x, y, to.z), nil
		end
	elseif y and p.y - y < 2.5 then
		to = V(to.x, p.y + (y - p.y) * math.min(1, dt * 20), to.z)
	else
		s.fall = 0
	end
	local f = T.inner(at)
	local yaw = math.atan2(f.b.x, f.b.z)
	if way and get(i, "AutoRotate") ~= false then
		local want = math.atan2(-way.x, -way.z)
		yaw += ((want - yaw + math.pi) % (2 * math.pi) - math.pi) * math.min(1, dt * 12)
	end
	if way or vector.magnitude(to - p) > 1e-4 then
		now_moving = false
		place(r, STATE[r], T.CFrame.new(to) * T.CFrame.Angles(0, yaw, 0), true)
		now_moving = true
	end
	if to.y < (get(W.space, "FallenPartsDestroyHeight") or -500) then
		W.destroy(s.parent)
		return
	end
	-- Arms and legs swing.
	h.cycle += if way then speed * dt * 0.75 else 0
	h.swing = (h.swing or 0) + ((if way then 1 else 0) - (h.swing or 0)) * math.min(1, dt * 10)
	local torso = W.child(s.parent, "Torso")
	if torso and not STATE[s.parent].bent and (way or h.swing > 0.02) then
		for _, j in STATE[torso].kids do
			local side = swings[STATE[j].name]
			local limb_ = side and STATE[j].props.Part1
			if limb_ and STATE[limb_].inspace then
				local hip = STATE[j].props.C0
				local off = hip * T.CFrame.new(0, 1, 0) * T.CFrame.Angles(math.sin(h.cycle) * 0.8 * h.swing * side, 0, 0) * T.CFrame.new(0, -1, 0)
				STATE[limb_].props.CFrame = torso.CFrame * off
				pose(limb_, STATE[limb_])
			end
		end
	end
end

-- Finding a way, with the engine's own search

METHODS.PathfindingService = { CreatePath = function(_, how)
	local p = W.new("Path")
	STATE[p].how = how or {}
	STATE[p].status = T.Enum.PathStatus.NoPath
	return p
end, FindPathAsync = function(i, a, b)
	local p = i:CreatePath()
	p:ComputeAsync(a, b)
	return p
end }
METHODS.Path = {
	ComputeAsync = function(i, a, b)
		local s = STATE[i]
		W.flush()
		local whole, points = host.find_way(a / STUDS, b / STUDS, (s.how.AgentRadius or 2) / STUDS, (s.how.AgentHeight or 5) / STUDS)
		s.points = {}
		for _, p in points do
			table.insert(s.points, T.PathWaypoint.new(p * STUDS))
		end
		s.status = if whole then T.Enum.PathStatus.Success else T.Enum.PathStatus.NoPath
	end,
	GetWaypoints = function(i) return STATE[i].points or {} end,
	CheckOcclusionAsync = function() return -1 end,
}
METHODS.Path.Destroy = nil
GET.Path = { Status = function(_, s) return s.status end }
EVENTS.Path = { "Blocked", "Unblocked" }

local noted = false
table.insert(W.early, function(dt)
	if joined then
		W.flush()
	end
	read_back()
	if W.move_player then
		W.move_player(dt)
	end
	drive(dt)
	for _, h in table.clone(W.people) do
		if STATE[h.human].live then
			walk(h, dt)
		end
	end
	W.flush()
	touches()
	if not noted and next(moved_by_script) then
		local under = host.player().under
		local i = under and objects[under]
		if i and moved_by_script[i] then
			noted = true
			once(`{W.full(i)} moves by its CFrame while the player stands on it. On Roblox it would slide away under their feet: leave it unanchored and move it with an AlignPosition, as the ready-made script movers does`)
		end
	end
	table.clear(moved_by_script)
end)
return W
