local Controls = require("controls")

-- Changes the plane while it stands on the ground. The engine builds each one from the
-- numbers of its component "Airplane", so there is no model to load.
local Hangar = {
	key = "c",
	two_d = false, -- the plane is inside the player in a 2D game
}

-- Sizes in meters. `physics` changes the component "PlanePhysics", whose fields are
-- explained in the editor. `eyes` is where the camera is in first person:
-- over the nose.
local KINDS = {
	{ kind = "Trainer", length = 7, span = 9.6, eyes = vec(0, 1.98, -1.2), sound = "propeller", distance = 14,
		physics = { top_speed = 42, stall_speed = 13, acceleration = 9, roll = 2.4, pitch = 1.5 } },
	{ kind = "Stunt", length = 6.4, span = 7.4, eyes = vec(0, 1.95, -0.5), sound = "propeller", distance = 13,
		physics = { top_speed = 58, stall_speed = 15, acceleration = 13, roll = 3.8, pitch = 2 } },
	{ kind = "Biplane", length = 6.2, span = 7.8, eyes = vec(0, 2.36, 0.25), sound = "propeller", distance = 13,
		physics = { top_speed = 35, stall_speed = 11, acceleration = 8, roll = 2.8, pitch = 1.9 } },
	{ kind = "Jet", length = 10.5, span = 7.6, eyes = vec(0, 2.2, -4.1), sound = "jet engine", distance = 19,
		physics = { top_speed = 90, stall_speed = 21, acceleration = 17, roll = 3.4, pitch = 1.3 } },
}

-- The colors of each, as a color picker shows them.
local COLORS = {
	Trainer = { color = { 233, 231, 226 }, accent = { 205, 56, 48 }, stripes = "One" },
	Stunt = { color = { 249, 196, 48 }, accent = { 48, 63, 101 }, stripes = "Two" },
	Biplane = { color = { 210, 63, 48 }, accent = { 238, 226, 198 }, stripes = "One" },
	Jet = { color = { 161, 173, 184 }, accent = { 70, 121, 178 }, stripes = "One" },
}

-- Components keep colors as light.
local function light(color)
	local parts = {}
	for index, part in ipairs(color) do
		parts[index] = (part / 255) ^ 2.2
	end
	return vec(parts[1], parts[2], parts[3])
end

function Hangar:start()
	self.chosen = 1
end

function Hangar:update()
	local plane = self.entity
	if not Controls.change_plane(self.key) or not plane.grounded or plane.air_speed > 1 then
		return
	end
	self.chosen = self.chosen % #KINDS + 1
	self:choose(KINDS[self.chosen])
	audio.play("click")
end

function Hangar:choose(new)
	local plane, looks = self.entity, COLORS[new.kind]
	local shown = self.two_d and find("Airplane") or plane
	shown:set("Airplane", {
		kind = new.kind,
		length = new.length,
		span = new.span,
		color = light(looks.color),
		accent = light(looks.accent),
		stripes = looks.stripes,
	})
	plane:set("PlanePhysics", new.physics)
	plane:set("AudioSource", { sound = new.sound })
	-- It drops the last bit onto its wheels.
	local flies = plane:script("plane")
	plane:teleport(flies.home + vec(0, 0.2, 0))
	plane.rotation = flies.heading
	local camera = find("Camera")
	for name, setting in pairs({ cockpit = "eyes", fly_camera = "distance" }) do
		local view = camera:script(name)
		if view then
			view[setting] = new[setting]
		end
	end
end

return Hangar
