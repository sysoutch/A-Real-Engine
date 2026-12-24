-- What the player wants, from the keyboard, a gamepad, or the buttons on a
-- touch screen. touch.lua fills in `held` and `tapped` with their names, and
-- pause.lua says when nothing counts.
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

-- True as long as the player wants to go up in the water.
function Controls.rise()
	return input.key("space") or input.pad("a") or Controls.held.Jump == true
end

-- How far the player turns the view, in pixels: with the mouse, or with a
-- finger that is dragged over the game.
function Controls.look()
	if Controls.paused then
		return vec()
	end
	return input.mouse_moved() + input.dragged() * 1.5
end

-- Whether the player digs, and whether they add ground. A finger on the game
-- only looks around, because there are buttons for both.
function Controls.dig()
	if Controls.paused then
		return false, false
	end
	local dig = Controls.held.Dig == true or input.pad("right trigger")
	local add = Controls.held.Add == true or input.pad("left trigger")
	if not input.touch() and not ui.hovered() then
		dig = dig or input.mouse("left")
		add = add or input.mouse("right")
	end
	return dig, add
end

return Controls
