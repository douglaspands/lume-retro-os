-- The notice of port-run (game-experience-tuning D18, task 18.3a): the port was made for
-- systems with glibc (a PortMaster download, almost always), and Lume is musl only (P-56).
-- Shown in the language of the system (en, pt, es) until a button is pressed or 10 s pass.

local TEXT = {
	en = {
		title = "This port cannot run on Lume",
		glibc = "It was built for systems with glibc. Lume runs only ports built for musl.",
		runtime = "It needs a PortMaster runtime (glibc). Lume runs only ports built for musl.",
		hint = "Press any button",
	},
	pt = {
		title = "Este port não roda no Lume",
		glibc = "Ele foi feito para sistemas com glibc. O Lume roda só ports feitos para musl.",
		runtime = "Ele precisa de um runtime do PortMaster (glibc). O Lume roda só ports feitos para musl.",
		hint = "Aperte qualquer botão",
	},
	es = {
		title = "Este port no funciona en Lume",
		glibc = "Fue hecho para sistemas con glibc. Lume solo ejecuta ports hechos para musl.",
		runtime = "Necesita un runtime de PortMaster (glibc). Lume solo ejecuta ports hechos para musl.",
		hint = "Pulsa cualquier botón",
	},
}

local text, reason, big, small
local started = 0
local LIMIT = 10
local ARMED = 0.5	-- a button held from the launch does not close it at once

function love.load(args)
	text = TEXT[args[1] or "en"] or TEXT.en
	reason = (args[2] == "runtime") and "runtime" or "glibc"
	local h = love.graphics.getHeight()
	big = love.graphics.newFont(math.floor(h / 16))
	small = love.graphics.newFont(math.floor(h / 24))
	started = love.timer.getTime()
end

local function close()
	if love.timer.getTime() - started >= ARMED then
		love.event.quit()
	end
end

function love.gamepadpressed() close() end
function love.joystickpressed() close() end
function love.keypressed() close() end

function love.update()
	if love.timer.getTime() - started >= LIMIT then
		love.event.quit()
	end
end

function love.draw()
	local w, h = love.graphics.getDimensions()
	love.graphics.clear(0.07, 0.07, 0.09)
	love.graphics.setColor(1, 1, 1)
	love.graphics.setFont(big)
	love.graphics.printf(text.title, w * 0.08, h * 0.28, w * 0.84, "center")
	love.graphics.setFont(small)
	love.graphics.printf(text[reason], w * 0.08, h * 0.45, w * 0.84, "center")
	love.graphics.setColor(0.6, 0.6, 0.65)
	love.graphics.printf(text.hint, w * 0.08, h * 0.78, w * 0.84, "center")
end
