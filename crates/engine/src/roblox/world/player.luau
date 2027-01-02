-- The one player who tries the game out: joining, the body, keys and mouse, tools, the camera, prompts to press and things to click.
local host, T, W = host, types, world
local STATE, METHODS, EVENTS, GET, SET, MADE, AFTER = W.STATE, W.METHODS, W.EVENTS, W.GET, W.SET, W.MADE, W.AFTER
local get, event, tell, once, start = W.get, W.event, W.tell, W.once, W.start
local V = vector.create
local STUDS = 3
local Enum = T.Enum
local function service(name)
	return W.game:GetService(name)
end

-- Joining and bodies

-- The parts of a body, in studs above the feet. Nothing of them is seen: the engine shows its own figure.
local BODY = {
	{ "HumanoidRootPart", V(0, 3, 0), V(2, 2, 1) }, { "LowerTorso", V(0, 2.2, 0), V(2, 0.4, 1) }, { "UpperTorso", V(0, 3.2, 0), V(2, 1.6, 1) }, { "Head", V(0, 4.6, 0), V(1.2, 1.2, 1.2) },
	{ "LeftUpperArm", V(-1.5, 3.37, 0), V(1, 1.2, 1) }, { "LeftLowerArm", V(-1.5, 2.78, 0), V(1, 1.05, 1) }, { "LeftHand", V(-1.5, 2.13, 0), V(1, 0.3, 1) },
	{ "RightUpperArm", V(1.5, 3.37, 0), V(1, 1.2, 1) }, { "RightLowerArm", V(1.5, 2.78, 0), V(1, 1.05, 1) }, { "RightHand", V(1.5, 2.13, 0), V(1, 0.3, 1) },
	{ "LeftUpperLeg", V(-0.5, 1.58, 0), V(1, 1.2, 1) }, { "LeftLowerLeg", V(-0.5, 0.8, 0), V(1, 1.2, 1) }, { "LeftFoot", V(-0.5, 0.15, 0), V(1, 0.3, 1) },
	{ "RightUpperLeg", V(0.5, 1.58, 0), V(1, 1.2, 1) }, { "RightLowerLeg", V(0.5, 0.8, 0), V(1, 1.2, 1) }, { "RightFoot", V(0.5, 0.15, 0), V(1, 0.3, 1) },
}
-- The joints between them: the name, what it holds, what hangs on that, and where it turns in studs above the feet.
local JOINTS = {
	{ "Root", "HumanoidRootPart", "LowerTorso", V(0, 2, 0) }, { "Waist", "LowerTorso", "UpperTorso", V(0, 2.4, 0) }, { "Neck", "UpperTorso", "Head", V(0, 4, 0) },
	{ "LeftShoulder", "UpperTorso", "LeftUpperArm", V(-1, 3.76, 0) }, { "LeftElbow", "LeftUpperArm", "LeftLowerArm", V(-1.5, 3.04, 0) }, { "LeftWrist", "LeftLowerArm", "LeftHand", V(-1.5, 2.28, 0) },
	{ "RightShoulder", "UpperTorso", "RightUpperArm", V(1, 3.76, 0) }, { "RightElbow", "RightUpperArm", "RightLowerArm", V(1.5, 3.04, 0) }, { "RightWrist", "RightLowerArm", "RightHand", V(1.5, 2.28, 0) },
	{ "LeftHip", "LowerTorso", "LeftUpperLeg", V(-0.5, 2, 0) }, { "LeftKnee", "LeftUpperLeg", "LeftLowerLeg", V(-0.5, 1.18, 0) }, { "LeftAnkle", "LeftLowerLeg", "LeftFoot", V(-0.5, 0.25, 0) },
	{ "RightHip", "LowerTorso", "RightUpperLeg", V(0.5, 2, 0) }, { "RightKnee", "RightUpperLeg", "RightLowerLeg", V(0.5, 1.18, 0) }, { "RightAnkle", "RightLowerLeg", "RightFoot", V(0.5, 0.25, 0) },
}
local function follow()
	local c = W.character
	if not c then
		return
	end
	local p = host.player()
	local turn = T.CFrame.new(p.feet * STUDS) * T.CFrame.Angles(0, p.facing, 0)
	for _, b in BODY do
		local part = W.child(c, b[1])
		if part then
			STATE[part].props.CFrame = turn * T.CFrame.new(b[2])
		end
	end
	-- What is held in the hand or worn goes along.
	for i, off in W.worn do
		local s = STATE[i]
		if s.live then
			i.CFrame = turn * off
		end
	end
	if p.feet.y * STUDS < (get(W.space, "FallenPartsDestroyHeight") or -500) then
		STATE[W.human].hp = math.max(STATE[W.human].hp, 0.1)
		W.human.Health = 0
	end
end
W.move_player = follow
-- Scripts have turned the joints of the player's body: the figure that the engine draws does the same.
local was_bent = false
function W.bent_player(on)
	if on then
		local p = host.player()
		local back = (T.CFrame.new(p.feet * STUDS) * T.CFrame.Angles(0, p.facing, 0)):Inverse()
		local all = {}
		for i = 2, #BODY do
			local part = W.child(W.character, BODY[i][1])
			if not part then
				on = false
				break
			end
			local f = T.inner(back * STATE[part].props.CFrame)
			table.insert(all, f.p)
			table.insert(all, f.r)
			table.insert(all, f.u)
			table.insert(all, f.b)
		end
		if on then
			host.player_pose(all)
		end
	end
	if was_bent and not on then
		host.player_pose({})
	end
	was_bent = on
end
W.worn = {}
function W.carry_player(f)
	local c = T.inner(f)
	host.player_place((c.p - V(0, 3, 0)) / STUDS, math.atan2(c.b.x, c.b.z))
	follow()
end

local function spawn_place(player)
	local wished = get(player, "RespawnLocation")
	if wished and STATE[wished].live then
		return wished
	end
	local all = {}
	W.each(W.space, function(i)
		if STATE[i].class.is.SpawnLocation and get(i, "Enabled") ~= false then
			local team = get(player, "Team")
			if get(i, "Neutral") or team and get(i, "TeamColor") == get(team, "TeamColor") then
				table.insert(all, i)
			end
		end
	end)
	return all[if #all > 0 then math.random(#all) else 1]
end
local loading = false
local function load_character(player)
	if loading then
		return
	end
	loading = true
	local old = W.character
	if old then
		tell(player, "CharacterRemoving", old)
		W.character, W.root, W.human = nil, nil, nil
		W.destroy(old)
	end
	table.clear(W.worn)
	local starter = service("StarterPlayer")
	local c = W.new("Model")
	STATE[c].name = STATE[player].name
	for _, b in BODY do
		local p = W.new("Part", c)
		local s = STATE[p]
		s.name = b[1]
		s.props.Size, s.props.CanCollide, s.props.CFrame = b[3], false, T.CFrame.new(b[2])
		s.props.Transparency = if b[1] == "HumanoidRootPart" then 1 else 0
		s.veiled, s.soft = true, true
	end
	c.PrimaryPart = c.HumanoidRootPart
	for _, j in JOINTS do
		local a, b = W.child(c, j[2]), W.child(c, j[3])
		W.new("Motor6D", b, { Name = j[1], Part0 = a, Part1 = b, C0 = T.CFrame.new(j[4] - STATE[a].props.CFrame.Position), C1 = T.CFrame.new(j[4] - STATE[b].props.CFrame.Position) })
	end
	local root = c.HumanoidRootPart
	for name, off in { RootRigAttachment = V(0, 0, 0), RootAttachment = V(0, 0, 0) } do
		W.new("Attachment", root, { Name = name, CFrame = T.CFrame.new(off) })
	end
	W.new("Attachment", c.RightHand, { Name = "RightGripAttachment" })
	local human = W.new("Humanoid", c)
	local h = STATE[human].props
	h.WalkSpeed, h.JumpHeight, h.JumpPower, h.UseJumpPower = get(starter, "CharacterWalkSpeed"), get(starter, "CharacterJumpHeight"), get(starter, "CharacterJumpPower"), get(starter, "CharacterUseJumpPower")
	h.RigType, h.DisplayName = Enum.HumanoidRigType.R15, STATE[player].name
	W.new("Animator", human)
	local scripts = starter:FindFirstChild("StarterCharacterScripts")
	for _, k in scripts and scripts:GetChildren() or {} do
		W.move(W.clone(k), c)
	end
	local at = spawn_place(player)
	local f = if at then at.CFrame.Rotation + at.Position + V(0, at.Size.y / 2 + 3, 0) else T.CFrame.new(0, 3, 0)
	W.character, W.root, W.human = c, root, human
	STATE[player].props.Character = c
	W.carry_player(f)
	host.player_look(select(2, f:ToOrientation()))
	W.move(c, W.space)
	W.set(human, "WalkSpeed", get(human, "WalkSpeed"))
	local high = if h.UseJumpPower then h.JumpPower ^ 2 / (2 * get(W.space, "Gravity")) else h.JumpHeight
	host.player_set({ speed = h.WalkSpeed / STUDS, jump = high / STUDS, gravity = get(W.space, "Gravity") / STUDS, still = false, shown = true })
	-- What the screen and the backpack start with comes anew with every body.
	local gui = W.child(player, "PlayerGui")
	for _, k in gui:GetChildren() do
		if get(k, "ResetOnSpawn") ~= false and STATE[k].from_start then
			W.destroy(k)
		end
	end
	for _, k in service("StarterGui"):GetChildren() do
		local there = W.child(gui, STATE[k].name)
		if not there or get(k, "ResetOnSpawn") ~= false and STATE[there].from_start then
			local n = W.clone(k)
			if n then
				STATE[n].from_start = true
				W.move(n, gui)
			end
		end
	end
	local pack = W.child(player, "Backpack")
	W.each(pack, W.destroy)
	for _, k in service("StarterPack"):GetChildren() do
		W.move(W.clone(k), pack)
	end
	loading = false
	W.changed(player, "Character")
	tell(player, "CharacterAdded", c)
	tell(player, "CharacterAppearanceLoaded", c)
	if at and (get(at, "Duration") or 0) > 0 then
		local field = W.new("ForceField", c)
		W.task.delay(get(at, "Duration"), W.destroy, field)
	end
end
function W.died()
	host.player_set({ still = true, shown = false })
	local player = W.player
	local c = W.character
	local wait = get(W.players, "RespawnTime") or 3
	if get(W.players, "CharacterAutoLoads") ~= false then
		W.start(function()
			W.task.wait(wait)
			if W.character == c then
				load_character(player)
			end
		end, { side = "server" })
	end
end
local healed = 0
table.insert(W.late, function(dt)
	healed += dt
	if healed >= 1 then
		healed = 0
		if W.human and STATE[W.human].hp > 0 then
			local s = STATE[W.human]
			local most = get(W.human, "MaxHealth")
			if s.hp < most then
				W.human.Health = s.hp + most / 100
			end
		end
	end
end)

METHODS.Players = {
	GetPlayers = function() return if W.player then { W.player } else {} end,
	GetPlayerFromCharacter = function(_, c) return if c ~= nil and c == W.character then W.player else nil end,
	GetPlayerByUserId = function(_, id) return if W.player and id == get(W.player, "UserId") then W.player else nil end,
	GetNameFromUserIdAsync = function(_, id) return if id == 1 then "Player1" else `Player{id}` end,
	GetUserIdFromNameAsync = function() return 1 end,
	GetUserThumbnailAsync = function() return "", true end,
	GetHumanoidDescriptionFromUserId = function() return W.new("HumanoidDescription") end,
	CreateHumanoidModelFromDescription = function() error("bodies of real players can only be made on Roblox", 2) end,
}
METHODS.Players.getPlayerFromCharacter = METHODS.Players.GetPlayerFromCharacter
EVENTS.Players = { "PlayerAdded", "PlayerRemoving", "PlayerMembershipChanged" }
GET.Players = {
	LocalPlayer = function() return if W.context().side == "client" then W.player else nil end,
	NumPlayers = function() return if W.player then 1 else 0 end,
}
METHODS.Player = {
	LoadCharacter = function(p) load_character(p) end,
	LoadCharacterAsync = function(p) load_character(p) end,
	Kick = function(_, why) host.log(`the player was kicked: {why or "no reason given"}`, false) end,
	GetMouse = function() return W.mouse end,
	IsInGroup = function() return false end, IsInGroupAsync = function() return false end, GetRankInGroup = function() return 0 end, GetRankInGroupAsync = function() return 0 end, GetRoleInGroup = function() return "Guest" end,
	IsFriendsWith = function() return false end, IsFriendsWithAsync = function() return false end, GetJoinData = function() return {} end, GetNetworkPing = function() return 0.03 end,
	HasAppearanceLoaded = function() return true end, DistanceFromCharacter = function(_, p) return if W.root then vector.magnitude(W.root.Position - p) else 0 end,
	Move = function() end, ClearCharacterAppearance = function() end, RequestStreamAroundAsync = function() end, AddReplicationFocus = function() end,
}
EVENTS.Player = { "CharacterAdded", "CharacterRemoving", "CharacterAppearanceLoaded", "Chatted", "Idled", "OnTeleport" }
AFTER.Player = {
	Character = function(p, s)
		if s.props.Character ~= W.character then
			once("Player.Character can be set to another body on Roblox only")
			s.props.Character = W.character
		end
	end,
	Team = function(p, s)
		if s.props.Team then
			s.props.TeamColor, s.props.Neutral = get(s.props.Team, "TeamColor"), false
		end
	end,
}
METHODS.Teams = { GetTeams = function(t) return t:GetChildren() end }
METHODS.Team = { GetPlayers = function(t) return if W.player and get(W.player, "Team") == t then { W.player } else {} end }
EVENTS.Team = { "PlayerAdded", "PlayerRemoved" }

local function join()
	local p = W.new("Player")
	local s = STATE[p]
	s.name = "Player1"
	s.props.UserId, s.props.DisplayName, s.props.AccountAge, s.props.Neutral = 1, "Player1", 365, true
	W.player = p
	W.new("PlayerGui", p)
	W.new("Backpack", p)
	local own = W.new("PlayerScripts", p)
	for _, k in service("StarterPlayer"):FindFirstChild("StarterPlayerScripts"):GetChildren() do
		W.move(W.clone(k), own)
	end
	W.move(p, W.players)
	for _, team in service("Teams"):GetChildren() do
		if get(team, "AutoAssignable") ~= false then
			p.Team = team
			break
		end
	end
	tell(W.players, "PlayerAdded", p)
	W.task.spawn(function()
		-- A server that loads its land first says when it is ready.
		while get(W.players, "CharacterAutoLoads") == false and not W.character do
			W.task.wait()
		end
		if not W.character then
			load_character(p)
		end
	end)
end
local stamps = 0
table.insert(W.early, function()
	stamps += 1
	-- The scripts of the server have begun by the time somebody joins.
	if stamps == 3 then
		join()
	end
end)

-- Tools in the hand

local GRIP = V(1.5, 2.0, -0.4)
function W.equip(human, tool)
	if human ~= W.human then
		return
	end
	local held = W.character:FindFirstChildOfClass("Tool")
	if held then
		STATE[held].held = nil
		W.each(held, function(p) W.worn[p] = nil end)
		W.move(held, W.child(W.player, "Backpack"))
		tell(held, "Unequipped")
	end
	if tool and tool ~= held then
		W.move(tool, W.character)
	end
end
table.insert(W.entered, function(i, s)
	if s.class.is.Tool and W.character and s.parent == W.character and not s.held then
		s.held = true
		local handle = W.child(i, "Handle")
		if handle then
			local grip = T.CFrame.new(GRIP) * T.CFrame.Angles(-math.pi / 2, 0, 0) * (get(i, "Grip") or T.CFrame.identity):Inverse()
			local from = handle.CFrame:Inverse()
			W.each(i, function(p)
				if STATE[p].class.is.BasePart then
					W.worn[p] = grip * (from * p.CFrame)
				end
			end)
		end
		W.task.defer(function()
			if s.held then
				tell(i, "Equipped", W.mouse)
			end
		end)
	elseif s.class.is.Accoutrement and W.character and s.parent == W.character then
		local handle = W.child(i, "Handle")
		if handle then
			W.worn[handle] = T.CFrame.new(0, 5.2, 0)
		end
	end
end)
EVENTS.Tool = { "Equipped", "Unequipped", "Activated", "Deactivated" }
METHODS.Tool = { Activate = function(i) tell(i, "Activated") end, Deactivate = function(i) tell(i, "Deactivated") end }

-- Keys, mouse and gamepad

local keys = { space = "Space", shift = "LeftShift", ctrl = "LeftControl", alt = "LeftAlt", tab = "Tab", enter = "Return", escape = "Escape", up = "Up", down = "Down", left = "Left", right = "Right", backspace = "Backspace", pad_a = "ButtonA", pad_b = "ButtonB", pad_x = "ButtonX", pad_y = "ButtonY", pad_lb = "ButtonL1", pad_rb = "ButtonR1", pad_lt = "ButtonL2", pad_rt = "ButtonR2", pad_ls = "ButtonL3", pad_rs = "ButtonR3", pad_up = "DPadUp", pad_down = "DPadDown", pad_left = "DPadLeft", pad_right = "DPadRight", pad_start = "ButtonStart", pad_back = "ButtonSelect" }
for n, word in { [0] = "Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine" } do
	keys[tostring(n)] = word
end
for n = 97, 122 do
	keys[string.char(n)] = string.char(n - 32)
end
for n = 1, 12 do
	keys["f" .. n] = "F" .. n
end
local buttons = { mouse1 = "MouseButton1", mouse2 = "MouseButton2", mouse3 = "MouseButton3" }
local held, last, mouse_at = {}, {}, T.Vector2.zero
local last_type = Enum.UserInputType.Keyboard
local function input(name, state)
	local k = keys[name]
	local pad = string.sub(name, 1, 4) == "pad_"
	local i = { KeyCode = if k then Enum.KeyCode[k] else Enum.KeyCode.Unknown, UserInputType = if buttons[name] then Enum.UserInputType[buttons[name]] elseif pad then Enum.UserInputType.Gamepad1 else Enum.UserInputType.Keyboard, UserInputState = Enum.UserInputState[state], Position = V(mouse_at.X, mouse_at.Y, 0), Delta = V(0, 0, 0) }
	function i.IsModifierKeyDown(_, m) return held[if m.Name == "Shift" then "shift" elseif m.Name == "Ctrl" then "ctrl" else "alt"] == true end
	i.Changed = W.signal()
	i.GetPropertyChangedSignal = function() return i.Changed end
	T.register(i, { __type = "InputObject" })
	return i
end
METHODS.UserInputService = {
	IsKeyDown = function(_, k)
		k = if T.typeof(k) == "string" then k else k.Name
		for name in held do
			if keys[name] == k then
				return true
			end
		end
		return false
	end,
	IsMouseButtonPressed = function(_, b)
		for name in held do
			if buttons[name] == b.Name then
				return true
			end
		end
		return false
	end,
	GetKeysPressed = function()
		local all = {}
		for name in held do
			if keys[name] then
				table.insert(all, input(name, "Begin"))
			end
		end
		return all
	end,
	GetMouseLocation = function() return mouse_at end,
	GetMouseDelta = function() return T.Vector2.zero end,
	GetLastInputType = function() return last_type end,
	GetFocusedTextBox = function() return W.typing end,
	GetStringForKeyCode = function(_, k) return if #k.Name == 1 then k.Name else k.Name end,
	GetConnectedGamepads = function() return {} end, GetGamepadConnected = function() return false end, GetGamepadState = function() return {} end, GetSupportedGamepadKeyCodes = function() return {} end,
	IsGamepadButtonDown = function(_, _, k)
		for name in held do
			if keys[name] == k.Name then
				return true
			end
		end
		return false
	end,
}
EVENTS.UserInputService = { "InputBegan", "InputEnded", "InputChanged", "JumpRequest", "LastInputTypeChanged", "TouchTap", "TouchStarted", "TouchEnded", "TouchMoved", "TouchPinch", "TouchPan", "WindowFocused", "WindowFocusReleased", "GamepadConnected", "GamepadDisconnected", "TextBoxFocused", "TextBoxFocusReleased" }
GET.UserInputService = { KeyboardEnabled = function() return true end, MouseEnabled = function() return true end, TouchEnabled = function() return false end, GamepadEnabled = function() return false end, VREnabled = function() return false end }
AFTER.UserInputService = { MouseBehavior = function(_, s) host.mouse(s.props.MouseBehavior.Name ~= "Default") end }

local actions = {}
METHODS.ContextActionService = {
	BindAction = function(_, name, f, _, ...)
		local all = {}
		for _, k in { ... } do
			all[if T.typeof(k) == "string" then k else k.Name] = true
		end
		table.insert(actions, 1, { name = name, f = f, keys = all, context = W.context() })
	end,
	BindActionAtPriority = function(i, name, f, touch, _, ...) METHODS.ContextActionService.BindAction(i, name, f, touch, ...) end,
	UnbindAction = function(_, name)
		for n, a in actions do
			if a.name == name then
				table.remove(actions, n)
				return
			end
		end
	end,
	UnbindAllActions = function() table.clear(actions) end,
	GetAllBoundActionInfo = function() return {} end,
	SetTitle = function() end, SetImage = function() end, SetPosition = function() end, SetDescription = function() end, GetButton = function() return nil end,
}

-- The mouse as older scripts know it
local mouse = W.new("PlayerMouse")
W.mouse = mouse
local function pointed()
	local from, way = host.pointer()
	local p = T.RaycastParams.new()
	p.FilterDescendantsInstances = if W.character then { W.character, get(mouse, "TargetFilter") } else { get(mouse, "TargetFilter") }
	local hit, at = W.cast(from * STUDS, way * 2000, p)
	return hit, at or (from * STUDS + way * 2000), from * STUDS, way
end
GET.Mouse = {
	Hit = function()
		local _, at, from = pointed()
		return T.CFrame.lookAt(at, at + (at - from))
	end,
	Target = function() return (pointed()) end,
	X = function() return mouse_at.X end,
	Y = function() return mouse_at.Y end,
	Origin = function()
		local _, at, from = pointed()
		return T.CFrame.lookAt(from, at)
	end,
	UnitRay = function()
		local _, _, from, way = pointed()
		return T.Ray.new(from, way)
	end,
	ViewSizeX = function() return host.screen().x end,
	ViewSizeY = function() return host.screen().y end,
}
EVENTS.Mouse = { "Button1Down", "Button1Up", "Button2Down", "Button2Up", "Move", "KeyDown", "KeyUp", "Idle", "WheelForward", "WheelBackward" }

local function press(name, down)
	local i = input(name, if down then "Begin" else "End")
	local taken = false
	if W.gui_pressed then
		taken = W.gui_pressed(name, down)
	end
	if W.typing then
		taken = true
	end
	if not taken then
		for _, a in table.clone(actions) do
			if a.keys[i.KeyCode.Name] or a.keys[i.UserInputType.Name] then
				local out
				start(function()
					out = a.f(a.name, i.UserInputState, i)
				end, a.context)
				if out == nil or out.Name ~= "Pass" then
					taken = true
					break
				end
			end
		end
	end
	if i.UserInputType ~= last_type then
		last_type = i.UserInputType
		tell(service("UserInputService"), "LastInputTypeChanged", last_type)
	end
	tell(service("UserInputService"), if down then "InputBegan" else "InputEnded", i, taken)
	if down and name == "space" then
		tell(service("UserInputService"), "JumpRequest")
	end
	if name == "mouse1" then
		tell(mouse, if down then "Button1Down" else "Button1Up")
		local tool = W.character and W.character:FindFirstChildOfClass("Tool")
		if tool and not taken and get(tool, "Enabled") ~= false then
			tell(tool, if down then "Activated" else "Deactivated")
		end
	elseif name == "mouse2" then
		tell(mouse, if down then "Button2Down" else "Button2Up")
	elseif keys[name] and #name == 1 then
		tell(mouse, if down then "KeyDown" else "KeyUp", name)
	end
	local n = tonumber(name)
	if down and not taken and n and n >= 1 and W.character and W.human then
		local all = W.child(W.player, "Backpack"):GetChildren()
		local now = W.character:FindFirstChildOfClass("Tool")
		W.order = W.order or {}
		local wish = W.tools()[n]
		if wish then
			W.equip(W.human, if wish == now then nil else wish)
		end
		all = nil
	end
	return taken
end
W.press = press
-- All tools of the player, always in the order in which they came.
local came = {}
function W.tools()
	local have = {}
	for _, where in { W.child(W.player, "Backpack"), W.character } do
		for _, k in where and where:GetChildren() or {} do
			if STATE[k].class.is.Tool then
				have[k] = true
			end
		end
	end
	for n = #came, 1, -1 do
		if not have[came[n]] then
			table.remove(came, n)
		else
			have[came[n]] = nil
		end
	end
	for k in have do
		table.insert(came, k)
	end
	return came
end

-- Prompts to press and things to click

local prompt_on, prompt_time = nil, 0
local hover
W.prompts, W.clicks = {}, {}
table.insert(W.entered, function(i, s)
	if s.class.is.ProximityPrompt then
		W.prompts[i] = true
	elseif s.class.is.ClickDetector then
		W.clicks[i] = true
	end
end)
table.insert(W.left, function(i) W.prompts[i], W.clicks[i] = nil, nil end)
EVENTS.ProximityPrompt = { "Triggered", "TriggerEnded", "PromptShown", "PromptHidden", "PromptButtonHoldBegan", "PromptButtonHoldEnded" }
EVENTS.ProximityPromptService = { "PromptTriggered", "PromptTriggerEnded", "PromptShown", "PromptHidden", "PromptButtonHoldBegan", "PromptButtonHoldEnded" }
EVENTS.ClickDetector = { "MouseClick", "RightMouseClick", "MouseHoverEnter", "MouseHoverLeave" }
METHODS.ProximityPrompt = {
	InputHoldBegin = function(i) W.trigger(i) end, InputHoldEnd = function() end,
}
local function place_of(i)
	local p = STATE[i].parent
	local s = p and STATE[p]
	if not s then
		return nil
	elseif s.class.is.BasePart then
		return p.Position
	elseif s.class.is.Attachment then
		return p.WorldPosition
	elseif s.class.is.Model then
		return p:GetPivot().Position
	end
	return nil
end
W.place_of = place_of
function W.trigger(i)
	tell(i, "Triggered", W.player)
	tell(service("ProximityPromptService"), "PromptTriggered", i, W.player)
end
local function near_things(dt)
	local best, far
	if W.root and STATE[W.human].hp > 0 then
		for i in W.prompts do
			if get(i, "Enabled") ~= false then
				local p = place_of(i)
				local d = p and vector.magnitude(p - W.root.Position)
				if d and d <= (get(i, "MaxActivationDistance") or 10) and (not far or d < far) then
					best, far = i, d
				end
			end
		end
	end
	if best ~= prompt_on then
		if prompt_on and STATE[prompt_on].live then
			tell(prompt_on, "PromptHidden")
		end
		prompt_on, prompt_time = best, 0
		W.prompt = best
		if best then
			tell(best, "PromptShown", Enum.ProximityPromptInputType.Keyboard)
		end
	end
	if best then
		local k = (get(best, "KeyboardKeyCode") or Enum.KeyCode.E).Name
		local on = false
		for name in held do
			on = on or keys[name] == k and not W.typing
		end
		local long = get(best, "HoldDuration") or 0
		if on and prompt_time >= 0 then
			prompt_time += dt
			if prompt_time >= long then
				prompt_time = -1
				W.trigger(best)
			end
		elseif not on then
			prompt_time = 0
		end
		W.prompt_part = if long > 0 then math.clamp(prompt_time / long, 0, 1) else 0
	end
	if next(W.clicks) then
		local hit = pointed()
		local found
		local p = hit
		while p and not found do
			found = p:FindFirstChildOfClass("ClickDetector")
			p = STATE[p].parent
			if p == W.space then
				break
			end
		end
		if found and W.root and vector.magnitude(hit.Position - W.root.Position) > (get(found, "MaxActivationDistance") or 32) then
			found = nil
		end
		if found ~= hover then
			if hover and STATE[hover].live then
				tell(hover, "MouseHoverLeave", W.player)
			end
			hover = found
			if found then
				tell(found, "MouseHoverEnter", W.player)
			end
		end
		if found and last.mouse1 then
			tell(found, "MouseClick", W.player)
		elseif found and last.mouse2 then
			tell(found, "RightMouseClick", W.player)
		end
	end
end

table.insert(W.early, function(dt)
	if not W.player then
		return
	end
	local down, fresh, x, y = host.keys()
	local at = T.Vector2.new(x, y)
	if at ~= mouse_at then
		local d = at - mouse_at
		mouse_at = at
		tell(mouse, "Move")
		local e = STATE[service("UserInputService")].signals.InputChanged
		if W.heard(e) then
			local i = input("mouse", "Change")
			i.UserInputType = Enum.UserInputType.MouseMovement
			i.Delta = V(d.X, d.Y, 0)
			W.fire(e, i, false)
		end
	end
	local now = {}
	for _, n in down do
		now[n] = true
	end
	table.clear(last)
	local quick = {}
	for _, n in fresh do
		if not held[n] and (keys[n] or buttons[n]) then
			held[n] = true
			if not press(n, true) then
				last[n] = true
			end
			if not now[n] then
				table.insert(quick, n)
			end
		end
	end
	near_things(dt)
	for n in table.clone(held) do
		if not now[n] then
			held[n] = nil
			press(n, false)
		end
	end
end)

-- The camera

GET.Camera = {
	CFrame = function(_, s)
		if s.placed then
			return s.placed
		end
		local at, r, u, b = host.view()
		return T.cf(at * STUDS, r, u, b)
	end,
	Focus = function(i, s) return if W.root then T.CFrame.new(W.root.Position) else i.CFrame end,
	ViewportSize = function()
		local v = host.screen()
		return T.Vector2.new(v.x, v.y)
	end,
}
GET.Camera.CoordinateFrame = GET.Camera.CFrame
local function film(i, s)
	if get(i, "CameraType").Name == "Scriptable" and s.placed then
		local f = T.inner(s.placed)
		host.camera(f.p / STUDS, (f.p - f.b * 10) / STUDS)
	else
		s.placed = nil
		host.camera(nil, nil)
	end
end
SET.Camera = { CFrame = function(i, s, f)
	if T.typeof(f) ~= "CFrame" then
		error("Unable to assign property CFrame. CoordinateFrame expected", 4)
	end
	if get(i, "CameraType").Name ~= "Scriptable" then
		once("Camera.CFrame only stays when CameraType is Scriptable")
		return
	end
	s.placed = f
	film(i, s)
end, Focus = function() end }
SET.Camera.CoordinateFrame = SET.Camera.CFrame
AFTER.Camera = {
	CameraType = function(i, s)
		if get(i, "CameraType").Name == "Scriptable" and not s.placed then
			s.placed = i.CFrame
		end
		film(i, s)
	end,
	FieldOfView = function(_, s) host.player_set({ fov = s.props.FieldOfView }) end,
}
local function project(at)
	local eye, r, u, b, fov = host.view()
	local d = at / STUDS - eye
	local x, y, z = vector.dot(d, r), vector.dot(d, u), -vector.dot(d, b)
	local size = host.screen()
	local k = size.y / 2 / math.tan(math.rad(fov) / 2)
	if z <= 0.01 then
		return V(size.x / 2 + x * 1000, size.y / 2 - y * 1000, z * STUDS), false
	end
	local p = V(size.x / 2 + x / z * k, size.y / 2 - y / z * k, z * STUDS)
	return p, p.x >= 0 and p.y >= 0 and p.x <= size.x and p.y <= size.y
end
W.project = project
local function unproject(x, y)
	local eye, r, u, b, fov = host.view()
	local size = host.screen()
	local k = math.tan(math.rad(fov) / 2)
	local way = -b + r * ((x / size.x * 2 - 1) * k * size.x / size.y) + u * ((1 - y / size.y * 2) * k)
	return T.Ray.new(eye * STUDS, T.unit(way))
end
METHODS.Camera = {
	WorldToViewportPoint = function(_, p) return project(p) end,
	WorldToScreenPoint = function(_, p)
		local at, on = project(p)
		return at - V(0, W.inset or 0, 0), on
	end,
	ViewportPointToRay = function(_, x, y) return unproject(x, y) end,
	ScreenPointToRay = function(_, x, y) return unproject(x, y + (W.inset or 0)) end,
	GetPartsObscuringTarget = function() return {} end,
}
function W.prepare()
	local c = W.new("Camera")
	STATE[c].name = "Camera"
	W.move(c, W.space)
	STATE[W.space].props.CurrentCamera = c
	-- Scripts of the land only work on Roblox. Here the land is there already.
	local land = service("ServerScriptService"):FindFirstChild("MakeTerrain")
	if land then
		W.destroy(land)
	end
end
return W
