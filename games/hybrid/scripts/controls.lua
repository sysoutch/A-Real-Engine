-- What the player wants, from the keyboard, a gamepad, or the buttons on a
-- touch screen. touch.lua fills in `held` and `tapped` with the names of those
-- buttons.
local Controls = { paused = false, held = {}, tapped = {} }

-- X is right, Y is up or forward. The length is at most 1.
function Controls.move()
	if Controls.paused then
		return vec()
	end
	local held = Controls.held
	local way = input.direction()
	local x = way.x + (held.Right and 1 or 0) - (held.Left and 1 or 0)
	local y = way.y + (held.Up and 1 or 0) - (held.Down and 1 or 0)
	return vec(x, y, 0):limited(1)
end

-- True in the frame in which the player asks for a jump.
function Controls.jump()
	if Controls.paused then
		return false
	end
	return input.key_pressed("space") or input.pad_pressed("a") or Controls.tapped.Jump == true
end

-- True while the player wants to go down in the water.
function Controls.dive()
	return input.key("c") or input.pad("left bumper") or Controls.held.Dive == true
end

-- For cars: throttle and steering from -1 to 1, and whether the handbrake is on.
-- Unlike when walking, both can be all the way at once.
function Controls.drive()
	local held = Controls.held
	local function axis(keys, more, less)
		local value = keys + (more and 1 or 0) - (less and 1 or 0)
		return math.max(-1, math.min(1, value))
	end
	local function key(name, other)
		return input.key(name) or input.key(other)
	end
	local stick = vec(input.pad_axis("left x"), input.pad_axis("left y"))
	local gas = (input.pad("right trigger") and 1 or 0) - (input.pad("left trigger") and 1 or 0)
	local throttle = axis(axis(gas, key("w", "up"), key("s", "down")), held.Up, held.Down)
	local steer = axis(axis(stick.x, key("d", "right"), key("a", "left")), held.Right, held.Left)
	if throttle == 0 then
		throttle = stick.y
	end
	return throttle, steer, input.key("space") or input.pad("a") or held.Handbrake == true
end

-- For planes: pitch, 1 is nose up, roll and yaw, 1 is right, all from -1 to 1. The
-- throttle says whether the player wants more, 1, or less, -1.
function Controls.fly()
	local held = Controls.held
	local function axis(stick, more, less)
		return math.max(-1, math.min(1, stick + (more and 1 or 0) - (less and 1 or 0)))
	end
	local key, pad, stick = input.key, input.pad, input.pad_axis
	return {
		pitch = axis(stick("left y"), key("up") or held.Up, key("down") or held.Down),
		roll = axis(stick("left x"), key("d") or key("right") or held.Right, key("a") or key("left") or held.Left),
		yaw = axis(0, key("e") or pad("right bumper"), key("q") or pad("left bumper")),
		throttle = axis(0, key("w") or pad("right trigger") or held.Faster, key("s") or pad("left trigger") or held.Slower),
		brake = key("space") or pad("a"),
	}
end

-- True in the frame in which the player wants another plane.
function Controls.change_plane(key)
	return input.key_pressed(key) or input.pad_pressed("x") or Controls.tapped.Plane == true
end

-- True in the frame in which the player wants on an animal, or off again.
function Controls.ride()
	return input.key_pressed("e") or input.pad_pressed("x") or Controls.tapped.Ride == true
end

-- True in the frame in which the player wants to begin anew.
function Controls.restart()
	return input.key_pressed("r") or input.pad_pressed("b")
end

-- How far the player turns the view, in pixels: with the mouse, or with a
-- finger that is dragged over the game.
function Controls.look()
	if Controls.paused then
		return vec()
	end
	return input.mouse_moved() + input.dragged() * 1.5
end

-- True in the frame in which the player wants to see the game another way.
function Controls.change_view(key)
	return input.key_pressed(key) or input.pad_pressed("y") or Controls.tapped.View == true
end

-- True in the frame in which the player puts a block, and in which they take
-- one away. With fingers there are buttons for both while a finger turns the
-- view. Otherwise a tap puts a block, or takes it while "Take" is held.
function Controls.build()
	if Controls.held.Build ~= nil then
		return Controls.tapped.Build, Controls.tapped.Take
	end
	local tap = input.mouse_pressed("left") and not ui.hovered()
	local take = Controls.held.Take == true
	return tap and not take, input.mouse_pressed("right") or (tap and take)
end

-- True while the player shoots. A finger on the game counts, one on a button
-- does not. While a finger turns the view, there is a button for it.
function Controls.fire()
	if Controls.held.Shoot ~= nil then
		return Controls.held.Shoot
	end
	return (input.mouse("left") and not ui.hovered()) or input.pad("right trigger")
end

return Controls
