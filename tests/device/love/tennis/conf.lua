-- Lume Tennis: tennis for two consoles, and a repeatable test of a match between them
function love.conf(t)
  t.identity = "lume-tennis"
  t.version = "11.5"
  t.window.title = "Lume Tennis"
  t.window.width = 640
  t.window.height = 480
  t.window.vsync = 1
  t.modules.physics = false
  t.modules.video = false
end
