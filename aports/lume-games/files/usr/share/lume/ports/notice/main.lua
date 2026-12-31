-- The notice of port-run (game-experience-tuning D18, task 18.3a; psp-n64-portmaster D7): the
-- port cannot run on this console, and why: no program for its processor (arch), no glibc
-- base on the card (base), a PortMaster runtime that is missing or not supported (runtime), or a
-- script on card 2 with a path of card 1 written in it (card).
-- Shown in the language of the system (en, pt, es) until a button is pressed or 10 s pass.

local TEXT = {
	en = {
		title = "This port cannot run on Lume",
		arch = "It has no program for the processor of this console.",
		base = "It needs the glibc environment of Lume, which is not installed on this card.",
		runtime = "It needs a PortMaster runtime that is missing or not supported.",
		card = "It only works from card 1. Copy it there.",
		hint = "Press any button",
	},
	pt = {
		title = "Este port não roda no Lume",
		arch = "Ele não tem programa para o processador deste console.",
		base = "Ele precisa do ambiente glibc do Lume, que não está instalado neste cartão.",
		runtime = "Ele precisa de um runtime do PortMaster que falta ou não é suportado.",
		card = "Ele só funciona no cartão 1. Copie-o para lá.",
		hint = "Aperte qualquer botão",
	},
	es = {
		title = "Este port no funciona en Lume",
		arch = "No tiene programa para el procesador de esta consola.",
		base = "Necesita el entorno glibc de Lume, que no está instalado en esta tarjeta.",
		runtime = "Necesita un runtime de PortMaster que falta o no es compatible.",
		card = "Solo funciona desde la tarjeta 1. Cópialo allí.",
		hint = "Pulsa cualquier botón",
	},
}

local REASONS = { arch = true, base = true, runtime = true, card = true }

local text, reason, big, small
local started = 0
local LIMIT = 10
local ARMED = 0.5	-- a button held from the launch does not close it at once

function love.load(args)
	text = TEXT[args[1] or "en"] or TEXT.en
	reason = REASONS[args[2] or ""] and args[2] or "base"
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
