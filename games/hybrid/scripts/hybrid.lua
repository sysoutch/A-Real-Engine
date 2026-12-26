local Controls = require("controls")

-- Changes how the whole world looks and where it is seen from, with keys, a gamepad or
-- the buttons inside this object. The player always moves in the same 3D world: only
-- what is seen differs. The groups inside "World" are switched on and off for it.
local Hybrid = {
	look = "3D", -- the names of the buttons in "Looks" and "Cameras"
	view = "Third person",
	ascii_3d = false, -- whether worlds with depth are made of letters
	ascii_2d = false, -- and flat ones
	look_key = "l",
	view_key = "v",
	ascii_key = "t",
}

-- `flat` worlds have a camera without far and near, and pictures as bright as they are.
local LOOKS = {
	{ name = "3D", style = "stylized", groups = { "World 3D", "Models" } },
	{ name = "Low poly", style = "low poly", groups = { "World 3D", "Models" } },
	{ name = "2D", style = "stylized", flat = true, pictures = true },
	{ name = "Pixel art", style = "pixel art", flat = true, pictures = true },
	{ name = "2D in 3D", style = "stylized", pictures = true, groups = { "World 3D", "Cutouts" } },
	{ name = "Pixel art in 3D", style = "pixel art", pictures = true, groups = { "World 3D", "Cutouts" } },
}

-- The scripts of the camera. An offset goes from the player to the camera.
local VIEWS = {
	{ name = "First person", script = "first_person" },
	{ name = "Third person", script = "orbit" },
	{ name = "Side", script = "follow", offset = vec(0, 2.5, 13), flat_offset = vec(0, 0, 20) },
	{ name = "From above", script = "follow", offset = vec(0, 16, 8), flat_offset = vec(0, 17.32, 10) },
	{ name = "Isometric", script = "follow", offset = vec(-11, 13, 11) },
}

local FLAT_SIZE = 14 -- how many meters of a flat world fit on the screen, from top to bottom
local FLAT_ABOVE = 2.5 -- from the side, more of the sky than of the ground
local ON, OFF = { 1, 0.62, 0.12, 1 }, { 1, 1, 1, 0.1 } -- colors of the buttons
local INK, PALE = { 0.05, 0.02, 0, 1 }, { 1, 1, 1, 1 } -- and of their icons
local ALWAYS = "Crates" -- the group that is there in every look

local function named(list, name)
	for index, one in ipairs(list) do
		if one.name == name then
			return one, index
		end
	end
	return list[1], 1
end

-- The one after `name` for which `fits` is true.
local function after(list, name, fits)
	local _, index = named(list, name)
	for step = 1, #list do
		local one = list[(index + step - 1) % #list + 1]
		if fits(one) then
			return one.name
		end
	end
	return name
end

local function has(list, wanted)
	for _, one in ipairs(list) do
		if one == wanted then
			return true
		end
	end
	return false
end

function Hybrid:start()
	self:show()
end

-- What says whether this world is made of letters: flat ones have a choice of their own.
local function letters(look)
	return look.flat and "ascii_2d" or "ascii_3d"
end

-- A flat world is only seen from the side and from above.
function Hybrid:shown_view(look)
	local view = named(VIEWS, self.view)
	if look.flat and not view.flat_offset then
		return named(VIEWS, "Side")
	end
	return view
end

-- For the coins. The other kind of world keeps its choice of letters.
function Hybrid:show_look(name, ascii)
	self.look = name
	self[letters(named(LOOKS, name))] = ascii
	self:show()
end

function Hybrid:update()
	local look = named(LOOKS, self.look)
	if input.key_pressed(self.look_key) or input.pad_pressed("x") then
		self.look = after(LOOKS, self.look, function()
			return true
		end)
		self:show()
	elseif Controls.change_view(self.view_key) then
		self.view = after(VIEWS, self:shown_view(look).name, function(view)
			return not look.flat or view.flat_offset ~= nil
		end)
		self:show()
	elseif input.key_pressed(self.ascii_key) or input.pad_pressed("b") then
		self[letters(look)] = not self[letters(look)]
		self:show()
	end
end

-- One of the buttons was pressed.
function Hybrid:on_toggle(button, on)
	if button.name == "ASCII" then
		self[letters(named(LOOKS, self.look))] = on
	elseif not on then
		return
	elseif button.parent.name == "Looks" then
		self.look = button.name
	else
		self.view = button.name
	end
	self:show()
end

function Hybrid:show()
	local look = named(LOOKS, self.look)
	local view = self:shown_view(look)
	style.set(look.style)
	style.set_ascii(self[letters(look)])
	self:show_world(look, view)
	self:show_player(look, view)
	self:show_camera(look, view)
	self:turn_pictures(view)
	self:show_buttons(look, view)
end

function Hybrid:show_world(look, view)
	local groups = look.groups or { "Flat ground", view.name == "Side" and "Flat side" or "Flat above" }
	for _, group in ipairs(find("World").children) do
		group.active = group.name == ALWAYS or has(groups, group.name)
	end
	for _, coin in ipairs(find_all("Coin")) do
		local model, picture = coin.children[1], coin.children[2]
		model.active, picture.active = not look.pictures, look.pictures == true
	end
end

function Hybrid:show_player(look, view)
	local player = find("Player")
	local side, eyes = view.name == "Side", view.name == "First person"
	for _, part in ipairs(player.children) do
		if part.name == "Body" then
			part.active = not look.pictures
		elseif part.name == "Side picture" then
			part.active = look.pictures == true and side
			part:set("Sprite", { unlit = look.flat == true })
		elseif part.name == "Picture" then
			part.active = look.pictures == true and not side and not eyes
			part:set("Sprite", { unlit = look.flat == true })
		elseif part.name == "Shadow" then
			part.active = look.flat == true and not side
		end
	end
	player:script("walk").side_only = side
	-- The ground of another look may end earlier, and from the side there is one line only.
	local place = player.position
	local z = side and 0 or math.max(-5.5, math.min(4.8, place.z))
	local x = math.max(-13.4, math.min(43.4, place.x))
	if x ~= place.x or z ~= place.z then
		player:teleport(vec(x, place.y + 0.1, z))
	end
end

function Hybrid:show_camera(look, view)
	local camera, player = find("Camera"), find("Player")
	for _, name in ipairs({ "first_person", "orbit", "follow" }) do
		camera:script(name).active = name == view.script
	end
	if look.flat then
		camera:set("Camera", { projection = { type = "Orthographic", height = FLAT_SIZE }, sky = false })
	else
		camera:set("Camera", { projection = "Perspective", sky = true })
	end
	if view.script == "follow" then
		local offset = look.flat and view.flat_offset or view.offset
		local height = look.flat and view.name == "Side" and FLAT_ABOVE or 0
		local follow = camera:script("follow")
		follow.offset, follow.height = offset, height
		camera.position = player.position + offset + vec(0, height, 0)
	end
end

-- The pictures look where the body did, as seen from the camera.
function Hybrid:turn_pictures(view)
	local away = view.offset
	if not away then
		local turn = math.rad(find("Camera"):script(view.script).turn)
		away = vec(math.sin(turn), 0, math.cos(turn))
	end
	local ahead = vec(-away.x, 0, -away.z):normalized()
	local right = vec(-ahead.z, 0, ahead.x)
	local player = find("Player")
	local way = player.children[1].forward
	for _, part in ipairs(player.children) do
		if part.name == "Picture" or part.name == "Side picture" then
			part:play_toward("idle", way:dot(right), way:dot(ahead))
		end
	end
end

local function show_button(button, on)
	button.on = on
	button:set("UiPanel", { color = on and ON or OFF })
	button:set("UiIcon", { color = on and INK or PALE })
end

-- It has an icon, its name, and for which worlds it is.
local function show_ascii(button, on, world)
	button.on = on
	button:set("UiPanel", { color = on and ON or OFF })
	local icon, name, where = table.unpack(button.children)
	icon:set("UiIcon", { color = on and INK or PALE })
	name:set("UiText", { color = on and INK or PALE })
	where:set("UiText", { color = on and INK or PALE, text = world })
end

function Hybrid:show_buttons(look, view)
	local ascii = self[letters(look)]
	for _, row in ipairs(self.entity.children) do
		if row.name == "Looks" then
			for _, button in ipairs(row.children) do
				show_button(button, button.name == look.name)
			end
		elseif row.name == "Cameras" then
			for _, button in ipairs(row.children) do
				show_button(button, button.name == view.name)
				button.visible = not look.flat or named(VIEWS, button.name).flat_offset ~= nil
			end
		elseif row.name == "ASCII" then
			show_ascii(row, ascii, look.flat and "in 2D" or "in 3D")
		elseif row.name == "Chosen" then
			row.text = look.name .. (ascii and ", ASCII, " or ", ") .. view.name
		end
	end
end

return Hybrid
