-- A bowl that lights up when the player comes close. From then on, the player
-- comes back here instead of to the start.
local Checkpoint = {
	reach = 3, -- meters
}

function Checkpoint:update()
	local player = find("Player")
	if self.lit or not player or not player.grounded then
		return
	end
	local way = player.position - self.entity.position
	if way:length() < self.reach then
		self.lit = true
		player:script("player").home = player.position + vec(0, 0.1, 0)
		self.entity.children[2]:emit(true)
		self.entity.children[3]:set("PointLight", { intensity = 16 })
		particles.play("magic", self.entity.position + vec(0, 1, 0))
		audio.play("coin", { pitch = 0.6 })
	end
end

return Checkpoint
