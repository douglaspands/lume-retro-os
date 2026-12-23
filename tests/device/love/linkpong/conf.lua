-- Link Pong: the test game of a LÖVE match between two consoles (lume-link 13)
function love.conf(t)
  t.identity = "linkpong"
  t.version = "11.5"
  t.window.title = "Link Pong"
  t.window.width = 640
  t.window.height = 480
  t.window.vsync = 1
  t.modules.physics = false
  t.modules.video = false
end
