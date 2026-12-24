-- Lume Tennis: the picture. The court is always seen from behind the player of this console.
--
-- Public interface:
--   view.project(x, y, z)       -> screen x, y and pixels per metre; metres, seen from the camera
--   view.to_camera(me, x, y)    -> the world of sim.lua (1/65536 m) in metres of player `me`'s camera
--   view.language(lang)         LANG of the system: Portuguese, Spanish, English for the others
--   view.draw(ui)  ui: me, state (match.state, or "alone"), game (state of sim.lua), names,
--     stats (match.stats), show (the line of measures)
-- project and to_camera are pure; only the drawing uses love.*.

local sim = require("sim")

local view = {}
local W = 640
local CAM = { y = -30, h = 13, f = 612, horizon = -40 }
local COLORS = { "3f8cff", "ff5a4f" }            -- the centre blue, the member red
local POINTS = { [0] = "0", "15", "30", "40" }

local TEXTS = {
  en = { waiting = "Waiting for the other console", waiting2 = "The match starts by itself",
    alone = "This game needs two consoles", alone2 = "In the game's menu: Play with another console",
    lost = "The other console left", lost2 = "Fn + Start goes back to the game list",
    version = "Different versions of the game", version2 = "The game must be the same on both consoles",
    point_me = "Your point!", point = "Point for %s", game_me = "Your game!", game = "Game for %s",
    won_me = "You won!", won = "%s won", again = "A  Play again", again_wait = "Waiting for the other player",
    serve = "%s to serve", fault = "Fault", spin = "Spin", flat = "Strong", lob = "Lob", aim = "Aim",
    net = "LINK  round trip %d ms   waited %d ms   checks %d   differences %d" },
  pt = { waiting = "Esperando o outro console", waiting2 = "A partida começa sozinha",
    alone = "Este jogo precisa de dois consoles", alone2 = "No menu do jogo: Jogar com outro console",
    lost = "O outro console saiu", lost2 = "Fn + Start volta para a lista de jogos",
    version = "Versões diferentes do jogo", version2 = "O jogo precisa ser igual nos dois consoles",
    point_me = "Ponto seu!", point = "Ponto do %s", game_me = "Game seu!", game = "Game do %s",
    won_me = "Você venceu!", won = "%s venceu", again = "A  Jogar de novo", again_wait = "Esperando o outro jogador",
    serve = "Saque do %s", fault = "Falta", spin = "Efeito", flat = "Forte", lob = "Lob", aim = "Mira",
    net = "REDE  ida e volta %d ms   espera %d ms   conferências %d   diferenças %d" },
  es = { waiting = "Esperando a la otra consola", waiting2 = "La partida empieza sola",
    alone = "Este juego necesita dos consolas", alone2 = "En el menú del juego: Jugar con otra consola",
    lost = "La otra consola salió", lost2 = "Fn + Start vuelve a la lista de juegos",
    version = "Versiones distintas del juego", version2 = "El juego debe ser igual en las dos consolas",
    point_me = "¡Punto tuyo!", point = "Punto de %s", game_me = "¡Juego tuyo!", game = "Juego de %s",
    won_me = "¡Ganaste!", won = "Ganó %s", again = "A  Jugar de nuevo", again_wait = "Esperando al otro jugador",
    serve = "Saca %s", fault = "Falta", spin = "Efecto", flat = "Fuerte", lob = "Globo", aim = "Dirección",
    net = "RED  ida y vuelta %d ms   espera %d ms   controles %d   diferencias %d" },
}
local T = TEXTS.en

function view.language(lang) T = TEXTS[(lang or ""):sub(1, 2)] or TEXTS.en end

function view.project(x, y, z)
  local k = CAM.f / math.max(1, y - CAM.y)
  return W / 2 + x * k, CAM.horizon + (CAM.h - z) * k, k
end

function view.to_camera(me, x, y)
  local d = sim.dir(me)
  return x * d / sim.U, y * d / sim.U
end

-- drawing --------------------------------------------------------------------------------------

local colors, fonts = {}, {}

local function color(hex, alpha)
  local c = colors[hex]
  if not c then
    c = {}
    for i = 1, 3 do c[i] = tonumber(hex:sub(i * 2 - 1, i * 2), 16) / 255 end
    colors[hex] = c
  end
  love.graphics.setColor(c[1], c[2], c[3], alpha or 1)
end

local function font(size)
  fonts[size] = fonts[size] or love.graphics.newFont(size)
  return fonts[size]
end

-- LÖVE's own font has no bold: the text is drawn twice, a pixel aside. Text wider than `room` is
-- drawn smaller. x is the middle, or the left with align = "left"; y is the middle.
local function text(s, x, y, size, hex, room, align)
  local f = font(size)
  while room and f:getWidth(s) + 1 > room and size > 9 do
    size = size - 1
    f = font(size)
  end
  if align ~= "left" then x = x - f:getWidth(s) / 2 end
  x, y = math.floor(x), math.floor(y - f:getHeight() / 2)
  love.graphics.setFont(f)
  color(hex or "ffffff")
  love.graphics.print(s, x, y)
  love.graphics.print(s, x + 1, y)
end

local function panel(x, y, w, h)
  color("0a0e16", 0.82)
  love.graphics.rectangle("fill", x, y, w, h, 8, 8)
end

local function banner(a, b)
  panel(120, 190, 400, 92)
  text(a, 320, 222, 30, "ffffff", 380)
  text(b, 320, 258, 18, "cfd6e2", 380)
end

local function quad(x0, y0, z0, x1, y1, z1)      -- opposite corners; flat, or standing when y0 == y1
  local ax, ay = view.project(x0, y0, z0)
  local bx, by = view.project(x1, y0, z0)
  local cx, cy = view.project(x1, y1, z1)
  local dx, dy = view.project(x0, y1, z1)
  love.graphics.polygon("fill", ax, ay, bx, by, cx, cy, dx, dy)
end

local function court()
  local hw, hl, sv, w = sim.TUNE.half_width, sim.TUNE.half_length, sim.TUNE.service, 0.13
  color("1f6b4a"); love.graphics.rectangle("fill", 0, 0, W, 480)
  color("143a4a"); love.graphics.rectangle("fill", 0, 0, W, 92)
  color("1b4c60")
  for i = 0, 39 do love.graphics.rectangle("fill", i * 16 + 3, 66 + (i * 7) % 9, 10, 26) end
  local function rect(x0, y0, x1, y1) quad(x0, y0, 0, x1, y1, 0) end
  color("2f7fb8"); rect(-hw, -hl, hw, hl)
  color("f4f6f8")
  rect(-hw, -hl, -hw + w, hl); rect(hw - w, -hl, hw, hl)
  rect(-hw, -hl, hw, -hl + w); rect(-hw, hl - w * 2, hw, hl)
  rect(-hw, -sv, hw, -sv + w); rect(-hw, sv - w * 1.6, hw, sv)   -- inside: the line is good
  rect(-w / 2, -sv, w / 2, sv)
end

local function net()
  local e, h = sim.TUNE.half_width + sim.TUNE.net_over, sim.TUNE.net
  color("0c121a", 0.45); quad(-e, 0, 0, e, 0, h)
  color("ffffff"); quad(-e, 0, h - 0.14, e, 0, h)
end

local function box(x, y, w, h, r, hex) color(hex); love.graphics.rectangle("fill", x, y, w, h, r, r) end

-- p: x, y in the camera's metres, run (radians), swing (0..1); back: seen from behind
local function player(p, hex, back)
  local g = love.graphics
  local x, y, k = view.project(p.x, p.y, 0)
  g.push()
  g.translate(x, y); g.scale(k * 2.4 / 100)      -- 100 units tall
  color("000000", 0.35); g.ellipse("fill", 0, 0, 30, 9)
  local step = math.sin(p.run) * 7
  local left, right = math.max(0, step), math.max(0, -step)
  box(-15, -30 + left, 11, 30 - left, 4, "e9b48c")
  box(4, -30 + right, 11, 30 - right, 4, "e9b48c")
  box(-18, -40, 36, 16, 5, "ffffff")
  box(-19, -70, 38, 36, 10, hex)
  local side = back and 1 or -1                   -- both are right-handed
  g.push()
  g.translate(side * 18, -62); g.rotate(side * (0.9 - p.swing * 2.6))
  box(-4, 0, 9, 26, 4, "e9b48c"); box(-1, 24, 4, 14, 1, "333333")
  color("ffffff", 0.35); g.ellipse("fill", 1, 50, 11, 15)
  g.setLineWidth(3); color("ffd34d"); g.ellipse("line", 1, 50, 11, 15)
  g.pop()
  color(back and "5b3a24" or "e9b48c"); g.circle("fill", 0, -83, 16)
  color(hex); g.arc("fill", "closed", 0, -86, 17, math.pi, 2 * math.pi)
  if back then
    box(-17, -88, 34, 4, 2, "ffffff")
  else
    box(-19, -88, 38, 5, 2, "ffffff")
    color("222222"); g.circle("fill", -6, -79, 2.4); g.circle("fill", 6, -79, 2.4)
  end
  g.pop()
end

local function ball(x, y, z)
  local g = love.graphics
  local gx, gy, k = view.project(x, y, 0)
  local sx, sy = view.project(x, y, z)
  color("000000", 0.4); g.ellipse("fill", gx, gy, k * 0.2, k * 0.08)
  local r = math.max(4, k * 0.2)
  color("e6ff3d"); g.circle("fill", sx, sy, r)
  g.setLineWidth(1); color("6b7a00"); g.circle("line", sx, sy, r)
end

local function mark(x, y)
  local mx, my, k = view.project(x, y, 0)
  love.graphics.setLineWidth(3)
  color("ffe04a"); love.graphics.ellipse("line", mx, my, k * 0.55, k * 0.24)
end

local function score(ui)
  panel(12, 12, 176, 60)
  for i, who in ipairs({ ui.me, 3 - ui.me }) do
    local y = i * 28
    color(COLORS[who]); love.graphics.rectangle("fill", 20, y - 8, 6, 16)
    text(ui.names[who], 34, y, 18, "ffffff", 76, "left")
    text(tostring(ui.game.games[who]), 118, y, 18, "aeb6c4")
    text(POINTS[ui.game.pts[who]], 160, y, 20)
  end
end

local function serve_hint(y)
  local g, size = love.graphics, 18
  local strokes = "B " .. T.spin .. "    A " .. T.flat .. "    X " .. T.lob .. "    "
  panel(130, y, 380, 34)
  while font(size):getWidth(strokes .. T.aim) + 34 > 364 do size = size - 1 end
  local f = font(size)
  local x = 320 - (f:getWidth(strokes .. T.aim) + 34) / 2
  text(strokes, x, y + 18, size, "ffffff", nil, "left")
  x = x + f:getWidth(strokes)
  local my = y + 17                               -- the arrows: LÖVE's own font has none
  g.polygon("fill", x, my, x + 11, my - 7, x + 11, my + 7)
  g.polygon("fill", x + 27, my, x + 16, my - 7, x + 16, my + 7)
  text(T.aim, x + 34, y + 18, size, "ffffff", nil, "left")
end

local function messages(ui, low, left)
  local s, me, other = ui.game, ui.me, ui.names[3 - ui.me]
  if s.phase == sim.SERVE or s.phase == sim.TOSS then
    if s.server == me then serve_hint(low) else
      panel(230, low, 180, 34)
      text(T.serve:format(ui.names[s.server]), 320, low + 18, 18, "ffffff", 168)
    end
  elseif s.phase == sim.FAULT then
    panel(230, low, 180, 34)
    text(T.fault, 320, low + 18, 18, "ffffff", 168)
  elseif s.phase == sim.POINT or s.phase == sim.OVER then
    local games = s.games[me] .. " – " .. s.games[3 - me]
    if s.phase == sim.OVER then
      -- the offer to play again only when A already counts; who won stays when the other leaves
      local offer = s.p[me].again == 1 and T.again_wait or s.timer > sim.TUNE.again_after and T.again or ""
      banner(s.winner == me and T.won_me or T.won:format(other), games .. "    " .. (left and T.lost or offer))
    elseif s.game_won == 1 then
      banner(s.won == me and T.game_me or T.game:format(other), games)
    else
      banner(s.won == me and T.point_me or T.point:format(other), POINTS[s.pts[me]] .. " – " .. POINTS[s.pts[3 - me]])
    end
  end
end

local function seen(ui, who)
  local p = ui.game.p[who]
  local x, y = view.to_camera(ui.me, p.x, p.y)
  -- a stroke waiting for the ball: the racket goes back, so the press is seen at once
  local swing = p.shot > 0 and -0.25 or p.swing / sim.TUNE.swing
  return { x = x, y = y, run = p.run * 14 / 60, swing = swing }
end

function view.draw(ui)
  court()
  local started = ui.stats and ui.stats.started
  if not started then
    player({ x = 0, y = -12, run = 0, swing = 0 }, COLORS[ui.me], true)
    net()
    local key = (ui.state == "alone" or ui.state == "version") and ui.state or "waiting"
    return banner(T[key], T[key .. "2"])
  end
  local s, me, other = ui.game, ui.me, 3 - ui.me
  local mine, theirs = seen(ui, me), seen(ui, other)
  local bx, by = view.to_camera(me, s.b.x, s.b.y)
  local bz = s.b.z / sim.U
  local mx, my = sim.mark(s)
  if mx then mark(view.to_camera(me, mx, my)) end
  player(theirs, COLORS[other], false)
  if by > 0 then ball(bx, by, bz) end
  net()
  if by <= 0 and by > mine.y then ball(bx, by, bz) end
  player(mine, COLORS[me], true)
  if by <= mine.y then ball(bx, by, bz) end
  score(ui)
  local n = ui.stats
  local line = ui.show or n.desync > 0            -- a difference is always shown
  if line then
    panel(12, 446, 616, 26)
    text(T.net:format(n.rtt * 1000, n.wait * 1000, n.hashes, n.desync), 320, 460, 15,
         n.desync > 0 and "ff8a80" or "b9f5c4", 604)
  end
  local left = ui.state == "lost" or ui.state == "ended"
  if left and s.phase ~= sim.OVER then return banner(T.lost, T.lost2) end
  messages(ui, line and 404 or 436, left)
end

return view
