-- What the player wants, from the keyboard, a gamepad, or the buttons on a
-- touch screen. touch.lua fills in `held`, `tapped` and `stick`, and pause.lua
-- says when nothing counts.
local Controls = { paused = false, held = {}, tapped = {}, stick = vec() }

-- X is right, Y is forward. The length is at most 1.
function Controls.move()
	if Controls.paused then
		return vec()
	end
	return (input.direction() + Controls.stick):limited(1)
end

-- True in the frame in which the player asks for a jump.
function Controls.jump()
	if Controls.paused then
		return false
	end
	return input.key_pressed("space") or input.pad_pressed("a") or Controls.tapped.Jump == true
end

-- How far the player turns the view, in pixels: with the mouse, or with a
-- finger that is dragged over the game.
function Controls.look()
	if Controls.paused then
		return vec()
	end
	return input.mouse_moved() + input.dragged() * 1.5
end

-- Which weapon is asked for: its number, or how many further.
function Controls.weapon()
	if Controls.paused then
		return nil, 0
	end
	for number = 1, 4 do
		if input.key_pressed(tostring(number)) then
			return number, 0
		end
	end
	local turned = input.scroll()
	if turned ~= 0 then
		return nil, turned > 0 and -1 or 1
	end
	if input.pad_pressed("right bumper") then
		return nil, 1
	end
	return nil, input.pad_pressed("left bumper") and -1 or 0
end

return Controls
