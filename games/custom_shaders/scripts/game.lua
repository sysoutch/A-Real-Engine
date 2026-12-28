-- Moves the camera between the shapes and the bar, and says what a click does: the
-- statue burns, the shield is hit, a glass is emptied, and all else gets a bullet hole.
local Game = {
	most = 80, -- so many holes stay
}

local PLACES = {
	Shapes = { from = vec(-14, 2.8, 6.9), to = vec(-14, 1.52, 0), hint = "Click the shield, the statue or the wall" },
	Bar = { from = vec(0, 3.0, 7.4), to = vec(0, 1.7, 0), hint = "Click the wall to shoot, or a glass to drink" },
}
-- On screens narrower than this the camera stands further back, but not so far that all gets
-- tiny: it then also moves from one side to the other.
local WIDE, FURTHEST = 1.6, 2.1
local SIDE = 4.2 -- meters from the middle of a place to its end
-- The button of the place where one is, and the other one.
local ON, INK = { 1, 0.62, 0.12, 1 }, { 0.05, 0.02, 0, 1 }
local OFF, PALE = { 0.02, 0.03, 0.05, 0.8 }, { 1, 1, 1, 1 }

function Game:start()
	self.holes = {}
	self:go("Shapes")
	self.from, self.to = self.place.from, self.place.to
end

function Game:go(name)
	self.place = PLACES[name]
	find("Hint").text = self.place.hint
	for _, label in ipairs({ "Life", "Health" }) do
		find(label).visible = name == "Bar"
	end
	for other in pairs(PLACES) do
		local chosen = other == name
		local button = find(other)
		button:set("UiPanel", { color = chosen and ON or OFF })
		button:set("UiText", { color = chosen and INK or PALE })
		button:set("UiIcon", { color = chosen and INK or PALE })
	end
end

function Game:shoot()
	local ray = camera.ray()
	if not ray then return end
	local hit = physics.raycast(ray.origin, ray.direction, 100)
	if not hit then return end
	local name = hit.object.name
	if name:find("^Glass") then
		hit.object:script("drink"):drink()
		audio.play("click", { volume = 0.5 })
		return
	end
	audio.play("hit", { volume = 0.4, variation = 0.2 })
	if name == "Statue" then
		hit.object:script("statue"):burn()
		return
	elseif name == "Shield" then
		hit.object:script("shield"):struck(hit.point)
		return
	end
	-- The plane of a hole looks up. Turned like this, it looks away from the wall.
	local n = hit.normal
	local turn = vec(math.deg(math.acos(math.max(-1, math.min(1, n.y)))), math.deg(math.atan(n.x, n.z)), 0)
	table.insert(self.holes, spawn("bullet_hole", hit.point, turn))
	if #self.holes > self.most then
		table.remove(self.holes, 1):destroy()
	end
end

function Game:update(dt)
	if input.mouse_pressed("left") and not ui.hovered() then
		self:shoot()
	end
	local near = 1 - math.exp(-dt * 4)
	self.from = self.from + (self.place.from - self.from) * near
	self.to = self.to + (self.place.to - self.to) * near
	-- Moves a little, so that one sees how the glass bends the things behind it.
	local t = time.now()
	local size = ui.size()
	local needed = math.max(WIDE * size.y / size.x, 1)
	local far = math.min(needed, FURTHEST)
	local middle = self.to + vec(math.sin(t * 0.4) * SIDE * (1 - far / needed), 0, 0)
	local sway = vec(math.sin(t * 0.35) * 0.7, math.sin(t * 0.27) * 0.12, 0)
	self.entity.position = middle + (self.from - self.to) * far + sway
	self.entity:look_at(middle)
end

return Game
