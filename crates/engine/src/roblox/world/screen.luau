-- The screen: ScreenGuis, signs in the world, and what Roblox shows by itself, such as the leaderboard and the health bar.
-- Everything is laid out here and then painted by the engine, and only when something has changed.
local host, T, W = host, types, world
local STATE, METHODS, EVENTS, GET, SET, AFTER = W.STATE, W.METHODS, W.EVENTS, W.GET, W.SET, W.AFTER
local get, tell, once = W.get, W.tell, W.once
local V = vector.create
local STUDS = 3
W.inset = 58

local dirty = true
local function stir()
	dirty = true
end
for _, c in { "GuiBase2d", "UIBase", "UIComponent", "LayerCollector", "ValueBase" } do
	AFTER[c] = { ["*"] = stir }
end
function W.screen_changed(s)
	if s.class.is.GuiBase2d or s.class.is.PlayerGui or s.class.is.Player or s.class.is.Folder or s.class.is.Configuration or s.class.is.Backpack or s.class.is.Model then
		dirty = true
	end
end

EVENTS.GuiObject = { "MouseEnter", "MouseLeave", "MouseMoved", "InputBegan", "InputEnded", "InputChanged", "TouchTap", "SelectionGained", "SelectionLost" }
EVENTS.GuiButton = { "Activated", "MouseButton1Click", "MouseButton1Down", "MouseButton1Up", "MouseButton2Click", "MouseButton2Down", "MouseButton2Up" }
EVENTS.TextBox = { "FocusLost", "Focused", "ReturnPressedFromOnScreenKeyboard" }
METHODS.GuiObject = {
	TweenPosition = function(i, to, dir, style, time, _, done)
		local t = W.game:GetService("TweenService"):Create(i, T.TweenInfo.new(time or 1, style, dir), { Position = to })
		if done then
			t.Completed:Once(done)
		end
		t:Play()
		return true
	end,
	TweenSize = function(i, to, dir, style, time, _, done)
		local t = W.game:GetService("TweenService"):Create(i, T.TweenInfo.new(time or 1, style, dir), { Size = to })
		if done then
			t.Completed:Once(done)
		end
		t:Play()
		return true
	end,
}
METHODS.TextBox = {
	CaptureFocus = function(i)
		W.typing = i
		tell(i, "Focused")
		stir()
	end,
	ReleaseFocus = function(i, entered)
		if W.typing == i then
			W.typing = nil
			tell(i, "FocusLost", entered == true)
			stir()
		end
	end,
	IsFocused = function(i) return W.typing == i end,
}
local function rect(i)
	return STATE[i].rect or { 0, 0, 0, 0 }
end
GET.GuiBase2d = {
	AbsolutePosition = function(i)
		W.lay()
		return T.Vector2.new(rect(i)[1], rect(i)[2] - W.inset)
	end,
	AbsoluteSize = function(i, s)
		W.lay()
		if s.class.is.LayerCollector and not s.rect then
			local v = host.screen()
			return T.Vector2.new(v.x, v.y)
		end
		return T.Vector2.new(rect(i)[3], rect(i)[4])
	end,
	AbsoluteRotation = function() return 0 end,
}
local function plain(text, rich)
	return if rich then (string.gsub(string.gsub(text, "<br%s*/?>", "\n"), "<[^>]->", "")) else text
end
local function wide(text, size)
	local most, lines = 0, 0
	for line in string.gmatch(text .. "\n", "(.-)\n") do
		most = math.max(most, host.text_width(line, size))
		lines += 1
	end
	return most, lines * size * 1.2
end
local function text_bounds(i)
	local w, h = wide(plain(get(i, "Text") or "", get(i, "RichText")), get(i, "TextSize") or 14)
	return T.Vector2.new(w, h)
end
for _, c in { "TextLabel", "TextButton", "TextBox" } do
	GET[c] = { TextBounds = text_bounds, TextFits = function() return true end }
end
GET.UIListLayout = { AbsoluteContentSize = function(_, s)
	W.lay()
	return T.Vector2.new(s.wide or 0, s.high or 0)
end }
GET.UIGridLayout = GET.UIListLayout

local ops, hits = {}, {}
local function rgb(c, hide)
	return { c.R, c.G, c.B, 1 - math.clamp(hide or 0, 0, 1) }
end
local function one(s, name)
	for _, k in s.kids do
		if STATE[k].class.name == name then
			return k
		end
	end
	return nil
end
local function size_in(i, w, h)
	local a, b, c, d = T.sides(get(i, "Size"))
	local x, y = a * w + b, c * h + d
	local only = get(i, "SizeConstraint")
	if only and only.Name == "RelativeXX" then
		y = c * w + d
	elseif only and only.Name == "RelativeYY" then
		x = a * h + b
	end
	return x, y
end
local function limits(i, s, x, y)
	local auto = get(i, "AutomaticSize")
	if auto and auto.Name ~= "None" then
		local w, h = 0, 0
		if s.class.is.TextLabel or s.class.is.TextButton or s.class.is.TextBox then
			w, h = wide(plain(get(i, "Text"), get(i, "RichText")), get(i, "TextSize"))
			w += 2
		else
			local list = one(s, "UIListLayout")
			local gap = if list then get(list, "Padding").Offset else 0
			local flat = list and get(list, "FillDirection").Name == "Horizontal"
			for _, k in s.kids do
				if STATE[k].class.is.GuiObject and get(k, "Visible") then
					local a, b = size_in(k, x, y)
					a, b = limits(k, STATE[k], a, b)
					if not list then
						local _, px, _, py = T.sides(get(k, "Position"))
						w, h = math.max(w, a + px), math.max(h, b + py)
					elseif flat then
						w, h = w + a + gap, math.max(h, b)
					else
						w, h = math.max(w, a), h + b + gap
					end
				end
			end
			if list and flat then w -= gap elseif list then h -= gap end
		end
		local pad = one(s, "UIPadding")
		if pad then
			w += get(pad, "PaddingLeft").Offset + get(pad, "PaddingRight").Offset
			h += get(pad, "PaddingTop").Offset + get(pad, "PaddingBottom").Offset
		end
		if auto.Name ~= "Y" then x = math.max(x, w) end
		if auto.Name ~= "X" then y = math.max(y, h) end
	end
	local a = one(s, "UIAspectRatioConstraint")
	if a then
		local r = get(a, "AspectRatio")
		if x / math.max(y, 1e-3) > r then x = y * r else y = x / r end
	end
	local c = one(s, "UISizeConstraint")
	if c then
		local low, high = get(c, "MinSize"), get(c, "MaxSize")
		x, y = math.clamp(x, low.X, math.max(low.X, high.X)), math.clamp(y, low.Y, math.max(low.Y, high.Y))
	end
	local k = one(s, "UIScale")
	if k then
		x, y = x * get(k, "Scale"), y * get(k, "Scale")
	end
	return x, y
end

local draw
local function children(s, x, y, w, h, clip, hide, scale)
	local pad = one(s, "UIPadding")
	if pad then
		local function side(n, of)
			local u = get(pad, n)
			return u.Scale * of + u.Offset
		end
		local l, t = side("PaddingLeft", w), side("PaddingTop", h)
		x, y, w, h = x + l, y + t, w - l - side("PaddingRight", w), h - t - side("PaddingBottom", h)
	end
	local all = {}
	for n, k in s.kids do
		local c = STATE[k].class
		if c.is.GuiObject and get(k, "Visible") then
			table.insert(all, { i = k, s = STATE[k], n = n, z = get(k, "ZIndex") or 1, o = get(k, "LayoutOrder") or 0 })
		end
	end
	local list, grid = one(s, "UIListLayout"), one(s, "UIGridLayout")
	local layout = list or grid
	if layout then
		local by_name = get(layout, "SortOrder").Name == "Name"
		table.sort(all, function(a, b)
			if by_name then
				return if a.s.name ~= b.s.name then a.s.name < b.s.name else a.n < b.n
			end
			return if a.o ~= b.o then a.o < b.o else a.n < b.n
		end)
		local ls = STATE[layout]
		local flat = get(layout, "FillDirection").Name == "Horizontal"
		local ha, va = get(layout, "HorizontalAlignment").Name, get(layout, "VerticalAlignment").Name
		local kx = if ha == "Center" then 0.5 elseif ha == "Right" then 1 else 0
		local ky = if va == "Center" then 0.5 elseif va == "Bottom" then 1 else 0
		if list then
			local p = get(list, "Padding")
			local gap = p.Scale * (if flat then w else h) + p.Offset
			local long, thick = -gap, 0
			for _, e in all do
				local a, b = size_in(e.i, w, h)
				e.w, e.h = limits(e.i, e.s, a, b)
				long += (if flat then e.w else e.h) + gap
				thick = math.max(thick, if flat then e.h else e.w)
			end
			long = math.max(long, 0)
			local at = if flat then x + (w - long) * kx else y + (h - long) * ky
			for _, e in all do
				if flat then
					e.x, e.y = at, y + (h - e.h) * ky
					at += e.w + gap
				else
					e.x, e.y = x + (w - e.w) * kx, at
					at += e.h + gap
				end
			end
			ls.wide, ls.high = if flat then long else thick, if flat then thick else long
		else
			local a, b, c, d = T.sides(get(grid, "CellSize"))
			local cw, ch = a * w + b, c * h + d
			a, b, c, d = T.sides(get(grid, "CellPadding"))
			local gx, gy = a * w + b, c * h + d
			local across = if flat then math.max(1, math.floor((w + gx + 0.01) / (cw + gx))) else math.max(1, math.floor((h + gy + 0.01) / (ch + gy)))
			local most = get(grid, "FillDirectionMaxCells") or 0
			if most > 0 then
				across = math.min(across, most)
			end
			local other = math.ceil(#all / across)
			local cols, rows = if flat then math.min(across, #all) else other, if flat then other else math.min(across, #all)
			local tw, th = cols * (cw + gx) - gx, rows * (ch + gy) - gy
			for n, e in all do
				local m, o = (n - 1) % across, math.floor((n - 1) / across)
				local cx, cy = if flat then m else o, if flat then o else m
				e.w, e.h = cw, ch
				e.x, e.y = x + (w - tw) * kx + cx * (cw + gx), y + (h - th) * ky + cy * (ch + gy)
			end
			ls.wide, ls.high = math.max(tw, 0), math.max(th, 0)
		end
	else
		for _, e in all do
			local a, b = size_in(e.i, w, h)
			e.w, e.h = limits(e.i, e.s, a, b)
			local px, ox, py, oy = T.sides(get(e.i, "Position"))
			local anchor = get(e.i, "AnchorPoint")
			e.x, e.y = x + px * w + ox - anchor.X * e.w, y + py * h + oy - anchor.Y * e.h
		end
	end
	table.sort(all, function(a, b) return if a.z ~= b.z then a.z < b.z else a.n < b.n end)
	for _, e in all do
		draw(e.i, e.s, e.x, e.y, e.w, e.h, clip, hide)
	end
end
local function cut(a, x, y, w, h)
	if not a then
		return { x, y, x + w, y + h }
	end
	return { math.max(a[1], x), math.max(a[2], y), math.min(a[3], x + w), math.min(a[4], y + h) }
end
local sides = { Left = 0, Center = 0.5, Right = 1, Top = 0, Bottom = 1 }
function draw(i, s, x, y, w, h, clip, hide)
	s.rect = { x, y, w, h }
	local group = s.class.is.CanvasGroup and get(i, "GroupTransparency") or 0
	hide = 1 - (1 - hide) * (1 - group)
	local function fade(t)
		return 1 - (1 - (t or 0)) * (1 - hide)
	end
	local corner, border, tint = one(s, "UICorner"), nil, one(s, "UIGradient")
	local words_border
	for _, k in s.kids do
		if STATE[k].class.name == "UIStroke" and get(k, "Enabled") ~= false then
			if get(k, "ApplyStrokeMode").Name == "Border" or not (s.class.is.TextLabel or s.class.is.TextButton) then border = k else words_border = k end
		end
	end
	local r = 0
	if corner then
		local u = get(corner, "CornerRadius")
		r = math.min(u.Scale * math.min(w, h) + u.Offset, math.min(w, h) / 2)
	end
	local c = get(i, "BackgroundColor3")
	if tint and get(tint, "Enabled") ~= false then
		local keys = get(tint, "Color").Keypoints
		local a, b = keys[1].Value, keys[#keys].Value
		c = T.Color3.new(c.R * (a.R + b.R) / 2, c.G * (a.G + b.G) / 2, c.B * (a.B + b.B) / 2)
	end
	local back_hide = fade(get(i, "BackgroundTransparency"))
	if back_hide < 0.99 or border then
		local edge = if border then { rgb(get(border, "Color"), fade(get(border, "Transparency"))), get(border, "Thickness") } else nil
		local thick = get(i, "BorderSizePixel") or 0
		if not edge and thick > 0 and not corner and get(i, "BorderColor3") then
			edge = { rgb(get(i, "BorderColor3"), back_hide), thick }
		end
		table.insert(ops, { kind = "box", x = x, y = y, w = w, h = h, r = r, color = rgb(c, back_hide), edge = edge and edge[1], thick = edge and edge[2], clip = clip })
	end
	if (s.class.is.ImageLabel or s.class.is.ImageButton) and (get(i, "ImageTransparency") or 0) < 1 and tostring(get(i, "Image") or "") ~= "" then
		once("pictures with an id of Roblox are shown as plain fields here")
		local m = get(i, "ImageColor3")
		table.insert(ops, { kind = "box", x = x + w * 0.1, y = y + h * 0.1, w = w * 0.8, h = h * 0.8, r = r, color = rgb(m, fade(0.55)), clip = clip })
	end
	local text = s.class.props.Text and get(i, "Text")
	if text and s.class.is.TextBox and text == "" and W.typing ~= i then
		text = get(i, "PlaceholderText")
	end
	if text and W.typing == i then
		text ..= "|"
	end
	if text and text ~= "" and (get(i, "TextTransparency") or 0) < 1 then
		local outline
		if words_border then
			outline = rgb(get(words_border, "Color"), fade(get(words_border, "Transparency")))
		elseif (get(i, "TextStrokeTransparency") or 1) < 1 then
			outline = rgb(get(i, "TextStrokeColor3"), fade(get(i, "TextStrokeTransparency")))
		end
		local font = get(i, "FontFace")
		local most = one(s, "UITextSizeConstraint")
		local px, py, pw, ph = x, y, w, h
		local pad = one(s, "UIPadding")
		if pad then
			px += get(pad, "PaddingLeft").Offset
			py += get(pad, "PaddingTop").Offset
			pw -= get(pad, "PaddingLeft").Offset + get(pad, "PaddingRight").Offset
			ph -= get(pad, "PaddingTop").Offset + get(pad, "PaddingBottom").Offset
		end
		table.insert(ops, {
			kind = "text", x = px, y = py, w = pw, h = ph, text = plain(text, get(i, "RichText")), size = get(i, "TextSize") or 14, scaled = get(i, "TextScaled") == true, most = most and get(most, "MaxTextSize") or nil,
			wrap = get(i, "TextWrapped") == true or get(i, "TextScaled") == true, ax = sides[get(i, "TextXAlignment").Name], ay = sides[get(i, "TextYAlignment").Name], color = rgb(get(i, "TextColor3"), fade(get(i, "TextTransparency"))),
			edge = outline, clip = clip, bold = font and (font.Bold or font.Weight and font.Weight.Value >= 600 or string.find(font.Family, "Bold") ~= nil or string.find(font.Family, "Fredoka") ~= nil or string.find(font.Family, "Luckiest") ~= nil) or false,
		})
	end
	if s.class.is.GuiButton or s.class.is.TextBox or get(i, "Active") or W.heard(s.signals.MouseEnter) or W.heard(s.signals.InputBegan) then
		table.insert(hits, { i = i, x = x, y = y, w = w, h = h, clip = clip, button = s.class.is.GuiButton or s.class.is.TextBox })
	end
	if s.class.is.ScrollingFrame then
		local a, b, c2, d = T.sides(get(i, "CanvasSize"))
		local cw, ch = math.max(a * w + b, w), math.max(c2 * h + d, h)
		local p = get(i, "CanvasPosition")
		children(s, x - p.X, y - p.Y, cw, ch, cut(clip, x, y, w, h), hide)
	else
		children(s, x, y, w, h, if get(i, "ClipsDescendants") or s.class.is.CanvasGroup then cut(clip, x, y, w, h) else clip, hide)
	end
end

-- Signs that hang in the world.
local signs = {}
table.insert(W.entered, function(i, s)
	if s.class.is.BillboardGui or s.class.is.SurfaceGui then
		signs[i] = true
	end
end)
table.insert(W.left, function(i, s)
	signs[i] = nil
	if s.class.is.GuiBase2d or s.class.is.ValueBase then
		stir()
	end
end)
table.insert(W.entered, function(_, s)
	if s.class.is.GuiBase2d or s.class.is.ValueBase or s.class.is.UIBase then
		stir()
	end
end)
local function sign(i, s, size)
	local on = get(i, "Adornee") or s.parent
	if not on or not STATE[on].live or get(i, "Enabled") == false then
		return
	end
	local o = STATE[on]
	local at = if o.class.is.Attachment then on.WorldPosition elseif o.class.is.PVInstance then on:GetPivot().Position else nil
	if not at then
		return
	end
	local w, h
	local _, _, _, _, fov = host.view()
	local k = size.y / 2 / math.tan(math.rad(fov) / 2)
	if s.class.is.BillboardGui then
		at += get(i, "StudsOffsetWorldSpace") or V(0, 0, 0)
		local off = get(i, "StudsOffset") or V(0, 0, 0)
		local f = T.inner(W.space.CurrentCamera.CFrame)
		at += f.r * off.x + f.u * off.y + f.b * off.z
		local p, seen = W.project(at)
		local most = get(i, "MaxDistance") or 0
		if p.z <= 0 or not seen or most > 0 and most < 1e8 and p.z > most then
			return
		end
		local a, b, c, d = T.sides(get(i, "Size"))
		w, h = a * k / p.z + b, c * k / p.z + d
		children(s, p.x - w / 2, p.y - h / 2, w, h, nil, 0)
	elseif o.class.is.BasePart then
		local n = T.normal(get(i, "Face") or T.Enum.NormalId.Front)
		local f, box = T.inner(on.CFrame), on.Size
		local out = f.r * n.x + f.u * n.y + f.b * n.z
		at += out * math.abs(vector.dot(box, n)) / 2
		local eye = W.space.CurrentCamera.CFrame.Position
		if vector.dot(eye - at, out) <= 0 then
			return
		end
		local p, seen = W.project(at)
		if p.z <= 0 or not seen then
			return
		end
		local ww, hh = if math.abs(n.x) > 0.5 then box.z else box.x, if math.abs(n.y) > 0.5 then box.z else box.y
		w, h = ww * k / p.z, hh * k / p.z
		local from = #ops
		local canvas = T.Vector2.new(ww * 50, hh * 50)
		if get(i, "SizingMode").Name == "FixedSize" then
			canvas = get(i, "CanvasSize")
		end
		children(s, 0, 0, canvas.X, canvas.Y, nil, 0)
		-- Made smaller to fit where the sign is. From the side it looks flatter than it should.
		local by = w / canvas.X
		for n2 = from + 1, #ops do
			local e = ops[n2]
			e.x, e.y, e.w, e.h = p.x - w / 2 + e.x * by, p.y - h / 2 + e.y * by, e.w * by, e.h * by
			if e.size then e.size *= by end
			if e.r then e.r *= by end
			if e.thick then e.thick *= by end
			if e.most then e.most *= by end
			if e.clip then e.clip = nil end
		end
	end
end

-- What Roblox shows by itself

local notices = {}
local off = {}
METHODS.StarterGui = {
	SetCore = function(_, name, v)
		if name == "SendNotification" then
			table.insert(notices, { title = tostring(v.Title or ""), text = tostring(v.Text or ""), till = W.time() + (v.Duration or 5) })
			stir()
		end
	end,
	GetCore = function() return nil end,
	SetCoreGuiEnabled = function(_, what, on)
		off[what.Name] = not on
		stir()
	end,
	GetCoreGuiEnabled = function(_, what) return not off[what.Name] end,
}
local white, grey, black = { 1, 1, 1, 1 }, { 1, 1, 1, 0.75 }, { 0.07, 0.07, 0.08, 0.62 }
local function label(x, y, w, h, text, size, ax, color, bold)
	table.insert(ops, { kind = "text", x = x, y = y, w = w, h = h, text = text, size = size, scaled = false, wrap = false, ax = ax, ay = 0.5, color = color or white, bold = bold or false })
end
local function short(n)
	if type(n) ~= "number" then
		return tostring(n)
	end
	for _, k in { { 1e9, "B" }, { 1e6, "M" }, { 1e4, "K" } } do
		if math.abs(n) >= k[1] then
			return string.format("%.1f%s", n / (if k[1] == 1e4 then 1000 else k[1]), k[2])
		end
	end
	return if n == math.floor(n) then string.format("%d", n) else string.format("%.2f", n)
end
local function own(size)
	local stats = W.player and W.child(W.player, "leaderstats")
	if stats and not off.PlayerList and not off.All then
		local cols = {}
		for _, k in STATE[stats].kids do
			if STATE[k].class.is.ValueBase then
				table.insert(cols, { STATE[k].name, short(get(k, "Value")) })
			end
		end
		local w = 120 + #cols * 72
		local x = size.x - w - 8
		table.insert(ops, { kind = "box", x = x, y = 66, w = w, h = 56, r = 8, color = black })
		label(x + 12, 66, 100, 26, "People", 13, 0, grey)
		label(x + 12, 92, 100, 28, STATE[W.player].name, 15, 0, white, true)
		for n, c in cols do
			label(x + 120 + (n - 1) * 72, 66, 64, 26, c[1], 13, 1, grey)
			label(x + 120 + (n - 1) * 72, 92, 64, 28, c[2], 15, 1, white, true)
		end
	end
	if W.human and not off.Health and not off.All then
		local hp, most = W.human.Health, W.human.MaxHealth
		if hp < most then
			local k = hp / most
			table.insert(ops, { kind = "box", x = size.x - 188, y = 26, w = 176, h = 10, r = 5, color = black })
			table.insert(ops, { kind = "box", x = size.x - 188, y = 26, w = math.max(176 * k, 1), h = 10, r = 5, color = if k > 0.5 then { 0.33, 0.85, 0.45, 1 } elseif k > 0.25 then { 0.95, 0.72, 0.25, 1 } else { 0.95, 0.3, 0.3, 1 } })
		end
	end
	if W.player and not off.Backpack and not off.All then
		local tools = W.tools()
		for n, t in tools do
			if n > 9 then break end
			local x = size.x / 2 - #tools * 31 + (n - 1) * 62
			local on = STATE[t].held
			table.insert(ops, { kind = "box", x = x, y = size.y - 68, w = 56, h = 56, r = 8, color = black, edge = if on then white else nil, thick = 2 })
			label(x + 4, size.y - 68, 14, 18, tostring(n), 12, 0, grey)
			table.insert(ops, { kind = "text", x = x + 3, y = size.y - 52, w = 50, h = 36, text = STATE[t].name, size = 12, scaled = false, wrap = true, ax = 0.5, ay = 0.5, color = white, bold = false })
		end
	end
	for n = #notices, 1, -1 do
		if notices[n].till < W.time() then
			table.remove(notices, n)
		end
	end
	for n, e in notices do
		local y = size.y - 20 - n * 76
		table.insert(ops, { kind = "box", x = size.x - 272, y = y, w = 260, h = 68, r = 8, color = black })
		label(size.x - 260, y + 6, 236, 24, e.title, 16, 0, white, true)
		label(size.x - 260, y + 30, 236, 30, e.text, 14, 0, grey)
	end
	local p = W.prompt
	if p and STATE[p].live and W.place_of(p) then
		local at, seen = W.project(W.place_of(p))
		if seen then
			local what, name = get(p, "ActionText"), get(p, "ObjectText")
			local w = math.max(host.text_width(what, 17), host.text_width(name or "", 13)) + 78
			local x, y = at.x - w / 2, at.y - 28
			table.insert(ops, { kind = "box", x = x, y = y, w = w, h = 56, r = 10, color = { 0.07, 0.07, 0.08, 0.8 } })
			table.insert(ops, { kind = "box", x = x + 10, y = y + 10, w = 36, h = 36, r = 8, color = { 1, 1, 1, 0.16 + 0.5 * (W.prompt_part or 0) }, edge = white, thick = 1.5 })
			label(x + 10, y + 10, 36, 36, (get(p, "KeyboardKeyCode") or T.Enum.KeyCode.E).Name, 18, 0.5, white, true)
			if name and name ~= "" then
				label(x + 58, y + 6, w - 66, 20, name, 13, 0, grey)
				label(x + 58, y + 25, w - 66, 24, what, 17, 0, white, true)
			else
				label(x + 58, y + 10, w - 66, 36, what, 17, 0, white, true)
			end
		end
	end
end

local old_size, signature = nil, ""
function W.lay()
	local size = host.screen()
	if not dirty and size == old_size then
		return
	end
	dirty, old_size = false, size
	ops, hits = {}, {}
	for i in signs do
		if STATE[i].live then
			sign(i, STATE[i], size)
		end
	end
	local gui = W.player and W.child(W.player, "PlayerGui")
	local all = {}
	for n, i in gui and STATE[gui].kids or {} do
		if STATE[i].class.is.ScreenGui and get(i, "Enabled") ~= false then
			table.insert(all, { i = i, n = n, o = get(i, "DisplayOrder") or 0 })
		end
	end
	table.sort(all, function(a, b) return if a.o ~= b.o then a.o < b.o else a.n < b.n end)
	for _, e in all do
		local s = STATE[e.i]
		local top = if get(e.i, "IgnoreGuiInset") then 0 else W.inset
		s.rect = { 0, top, size.x, size.y - top }
		children(s, 0, top, size.x, size.y - top, nil, 0)
	end
	own(size)
	host.draw(ops)
end
table.insert(W.late, function()
	local hp = W.human and STATE[W.human].hp or 0
	local held = 0
	for _, t in W.player and W.tools() or {} do
		held += if STATE[t].held then 1000 else 1
	end
	local new = `{hp} {held} {#notices} {W.prompt_part} {W.human and W.human.MaxHealth}`
	if next(signs) or W.prompt or #notices > 0 or new ~= signature then
		signature = new
		stir()
	end
	W.lay()
end)

-- Pressing things

local function under(x, y)
	for n = #hits, 1, -1 do
		local h = hits[n]
		local c = h.clip
		if x >= h.x and y >= h.y and x <= h.x + h.w and y <= h.y + h.h and (not c or x >= c[1] and y >= c[2] and x <= c[3] and y <= c[4]) then
			return h
		end
	end
	return nil
end
local function input(kind, state)
	local m = W.game:GetService("UserInputService"):GetMouseLocation()
	local i = { KeyCode = T.Enum.KeyCode.Unknown, UserInputType = T.Enum.UserInputType[kind], UserInputState = T.Enum.UserInputState[state], Position = V(m.X, m.Y, 0), Delta = V(0, 0, 0) }
	T.register(i, { __type = "InputObject" })
	return i
end
function W.click(i)
	local s = STATE[i]
	if s.class.is.TextBox then
		i:CaptureFocus()
		return
	end
	tell(i, "MouseButton1Down", 0, 0)
	tell(i, "MouseButton1Up", 0, 0)
	tell(i, "MouseButton1Click")
	tell(i, "Activated", input("MouseButton1", "End"), 1)
end
local down_on
local letters = { space = " ", ["comma"] = ",", ["period"] = ".", ["minus"] = "-" }
function W.gui_pressed(name, down)
	if W.typing and down then
		local box = W.typing
		if name == "enter" then
			box:ReleaseFocus(true)
			return true
		elseif name == "escape" then
			box:ReleaseFocus(false)
			return true
		elseif name == "backspace" then
			box.Text = string.sub(box.Text, 1, -2)
			return true
		elseif #name == 1 or letters[name] then
			local c = letters[name] or name
			box.Text ..= if W.game:GetService("UserInputService"):IsKeyDown(T.Enum.KeyCode.LeftShift) then string.upper(c) else c
			return true
		end
	end
	if name ~= "mouse1" and name ~= "mouse2" then
		return false
	end
	W.lay()
	local m = W.game:GetService("UserInputService"):GetMouseLocation()
	local h = under(m.X, m.Y)
	if down then
		if W.typing and (not h or h.i ~= W.typing) then
			W.typing:ReleaseFocus(false)
		end
		down_on = h and h.i
		if h then
			tell(h.i, "InputBegan", input(if name == "mouse1" then "MouseButton1" else "MouseButton2", "Begin"))
			if name == "mouse1" and STATE[h.i].class.is.GuiButton then
				tell(h.i, "MouseButton1Down", m.X, m.Y)
			end
		end
	elseif h and down_on == h.i then
		tell(h.i, "InputEnded", input(if name == "mouse1" then "MouseButton1" else "MouseButton2", "End"))
		if STATE[h.i].class.is.TextBox then
			h.i:CaptureFocus()
		elseif STATE[h.i].class.is.GuiButton and get(h.i, "Active") ~= false then
			if name == "mouse1" then
				tell(h.i, "MouseButton1Up", m.X, m.Y)
				tell(h.i, "MouseButton1Click")
				tell(h.i, "Activated", input("MouseButton1", "End"), 1)
			else
				tell(h.i, "MouseButton2Click")
			end
		end
	end
	return h ~= nil
end
local over
table.insert(W.early, function()
	if not W.player then
		return
	end
	local m = W.game:GetService("UserInputService"):GetMouseLocation()
	local h = under(m.X, m.Y)
	local i = h and h.i
	if i ~= over then
		if over and STATE[over].live then
			tell(over, "MouseLeave", m.X, m.Y)
		end
		over = i
		if i then
			tell(i, "MouseEnter", m.X, m.Y)
		end
	end
end)

-- What can be pressed right now, for AI tools, and pressing it by its name or its words.
function W.pressable()
	W.lay()
	local all = {}
	for _, h in hits do
		if h.button then
			local s = STATE[h.i]
			table.insert(all, { kind = if s.class.is.TextBox then "box" else "button", name = W.full(h.i), words = if s.class.props.Text then plain(get(h.i, "Text"), get(h.i, "RichText")) else nil })
		end
	end
	for i in W.prompts do
		if get(i, "Enabled") ~= false then
			local p = W.place_of(i)
			local d = p and W.root and math.round(vector.magnitude(p - W.root.Position))
			table.insert(all, { kind = "prompt", name = W.full(i), words = get(i, "ActionText"), studs_away = d, in_reach = W.prompt == i })
		end
	end
	for i in W.clicks do
		table.insert(all, { kind = "click", name = W.full(i) })
	end
	return all
end
function W.press_by_name(name)
	W.lay()
	local function same(i, words)
		return W.full(i) == name or STATE[i].name == name or words and string.lower(words) == string.lower(name)
	end
	for n = #hits, 1, -1 do
		local h = hits[n]
		if h.button and same(h.i, STATE[h.i].class.props.Text and plain(get(h.i, "Text"), get(h.i, "RichText"))) then
			W.click(h.i)
			return W.full(h.i)
		end
	end
	for i in W.prompts do
		if same(i, get(i, "ActionText")) then
			if W.prompt ~= i then
				return nil, `the player is too far away from {W.full(i)}`
			end
			W.trigger(i)
			return W.full(i)
		end
	end
	for i in W.clicks do
		if same(i) then
			tell(i, "MouseClick", W.player)
			return W.full(i)
		end
	end
	return nil, `there is nothing to press with the name '{name}'`
end
return W
