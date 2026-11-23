-- The notice of port-run (game-experience-tuning D18, task 18.3a): a port that cannot run on
-- Lume. Run by the system LOVE: love /usr/share/lume/ports/notice <lang> <reason>
function love.conf(t)
	t.identity = nil
	t.window.title = "Lume"
	t.window.fullscreen = true
	t.modules.audio = false
	t.modules.sound = false
	t.modules.physics = false
	t.modules.video = false
	t.modules.mouse = false
	t.modules.touch = false
end
