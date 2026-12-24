-- The camera and the texts of Lume Tennis (openspec: lume-tennis, spec "Câmera atrás do próprio
-- jogador", "Textos no idioma do sistema" and the notices). The drawing runs on a LÖVE that only
-- writes down the texts and the ellipses.
package.path = arg[0]:match("^(.*/)") .. "?.lua;" .. package.path
local h = require("harness")
local sim = require("sim")
local view = require("view")
local case, eq, ok = h.case, h.eq, h.ok
local U = sim.U

local printed, rings
local nothing = setmetatable({}, { __index = function() return function() end end })
love = { graphics = setmetatable({
  newFont = function(size)
    return { getWidth = function(_, s) return #s * size * 0.5 end, getHeight = function() return size end }
  end,
  print = function(s) printed[#printed + 1] = s end,
  ellipse = function(mode, x, y) rings[#rings + 1] = { mode = mode, x = x, y = y } end,
}, { __index = nothing }) }

local function draw(me, state, game, o)
  printed, rings = {}, {}
  local ui = { me = me, state = state, game = game, names = { "R36S", "GA36" }, show = false,
               stats = game and { started = 1, hashes = 7, desync = 0, rtt = 0.012, wait = 0.5 } }
  for k, v in pairs(o or {}) do ui[k] = v end
  view.draw(ui)
  return table.concat(printed, "\n")
end

local function has(text, piece) ok(text:find(piece, 1, true), "no '" .. piece .. "' in: " .. text:gsub("\n", " / ")) end
local function has_not(text, piece) ok(not text:find(piece, 1, true), "'" .. piece .. "' in: " .. text:gsub("\n", " / ")) end

local function on_screen(me, x, y, z)
  local cx, cy = view.to_camera(me, x * U, y * U)
  return view.project(cx, cy, z or 0)
end

case("each player is at the bottom of his own screen, larger, and the other at the back", function()
  local s = sim.new()
  for me = 1, 2 do
    local mine, theirs = s.p[me], s.p[3 - me]
    local _, my, mk = on_screen(me, mine.x / U, mine.y / U)
    local _, ty, tk = on_screen(me, theirs.x / U, theirs.y / U)
    ok(my > ty + 100, "mine at " .. my .. ", the other at " .. ty)
    ok(mk > tk, "mine is not the larger"); ok(my <= 480 and ty >= 0, "out of the screen")
  end
end)

case("the camera is the same for both: the mirrored place is at the same pixel", function()
  for _, p in ipairs({ { 0, -12, 0 }, { 3, -4, 1 }, { -5.5, 11.9, 0 }, { 2, 6, 3 } }) do
    local x1, y1, k1 = on_screen(1, p[1], p[2], p[3])
    local x2, y2, k2 = on_screen(2, -p[1], -p[2], p[3])
    eq(x2, x1, "x"); eq(y2, y1, "y"); eq(k2, k1, "scale")
  end
end)

case("a ball to the right of the centre goes right on his screen and left on the other", function()
  for _, y in ipairs({ -11, -3, 0, 3, 11 }) do
    ok(on_screen(1, 2, y) > on_screen(1, 1, y), "the centre's screen")
    ok(on_screen(2, 2, y) < on_screen(2, 1, y), "the member's screen")
    eq(on_screen(1, 0, y), 320, "the middle"); eq(on_screen(2, 0, y), 320, "the middle")
  end
end)

case("the D-pad to the right goes right on his own screen", function()
  for me = 1, 2 do
    local s = sim.new()
    local before = on_screen(me, s.p[me].x / U, s.p[me].y / U)
    for _ = 1, 10 do sim.step(s, me == 1 and sim.RIGHT or 0, me == 2 and sim.RIGHT or 0) end
    ok(on_screen(me, s.p[me].x / U, s.p[me].y / U) > before + 5, "player " .. me)
  end
end)

case("higher is up, farther is smaller, and the whole court fits", function()
  local _, low = view.project(0, 0, 0)
  local _, high = view.project(0, 0, 2)
  ok(high < low, "height")
  local _, _, near = view.project(0, -5, 0)
  local _, _, far = view.project(0, 5, 0)
  ok(far < near, "distance")
  for _, x in ipairs({ -5.5, 5.5 }) do
    for _, y in ipairs({ -11.9, 11.9 }) do
      local sx, sy = view.project(x, y, 0)
      ok(sx >= 0 and sx <= 640 and sy >= 0 and sy <= 480, "corner at " .. sx .. "," .. sy)
    end
  end
end)

case("the shadow and the mark of the bounce are drawn at their places, on both", function()
  for me = 1, 2 do
    local s = sim.new()
    sim.step(s, 0, 0); sim.step(s, sim.A, 0)
    for _ = 1, 35 do sim.step(s, 0, 0) end
    sim.step(s, sim.A, 0)
    for _ = 1, 5 do sim.step(s, 0, 0) end
    local mx, my = sim.mark(s)
    local function drawn(mode, x, y)
      local sx, sy = on_screen(me, x / U, y / U)
      for _, r in ipairs(rings) do
        if r.mode == mode and math.abs(r.x - sx) < 1e-6 and math.abs(r.y - sy) < 1e-6 then return true end
      end
      return false
    end
    draw(me, "playing", s)
    ok(drawn("line", mx, my), "no mark"); ok(drawn("fill", s.b.x, s.b.y), "no shadow")
    while s.bounces == 0 do sim.step(s, 0, 0) end
    draw(me, "playing", s)
    ok(not drawn("line", mx, my), "the mark stays after the bounce"); ok(drawn("fill", s.b.x, s.b.y), "no shadow")
  end
end)

case("the score has the player of this console in the first line", function()
  local s = sim.new()
  s.pts, s.games = { 1, 3 }, { 2, 0 }
  local text = draw(1, "playing", s)
  ok(text:find("R36S.*\n2\n.*15\n.*GA36.*\n0\n.*40") ~= nil, text)
  text = draw(2, "playing", s)
  ok(text:find("GA36.*\n0\n.*40\n.*R36S.*\n2\n.*15") ~= nil, text)
end)

local LANGS = {
  { "pt_BR.UTF-8", "Esperando o outro console", "precisa de dois consoles", "O outro console saiu",
    "precisa ser igual", "Esperando o outro jogador", "Falta" },
  { "es_ES", "Esperando a la otra consola", "necesita dos consolas", "La otra consola salió",
    "debe ser igual", "Esperando al otro jugador", "Falta" },
  { "en_US", "Waiting for the other console", "needs two consoles", "The other console left",
    "must be the same", "Waiting for the other player", "Fault" },
}

case("the notices follow the language, and other languages are in English", function()
  local list = { LANGS[1], LANGS[2], LANGS[3] }
  for _, lang in ipairs({ "fr_FR", "C", "" }) do list[#list + 1] = { lang, unpack(LANGS[3], 2) } end
  for _, l in ipairs(list) do
    view.language(l[1])
    has(draw(1, "waiting"), l[2])
    has(draw(1, "alone"), l[3])
    has(draw(2, "version"), l[5])
    local s = sim.new()
    has(draw(1, "lost", s), l[4])
    has(draw(1, "lost", s), "Fn + Start")
    s.phase = sim.FAULT
    has(draw(1, "playing", s), l[7])
    s.phase, s.winner = sim.OVER, 1
    has_not(draw(1, "playing", s), l[6])
    s.p[1].again = 1
    has(draw(1, "playing", s), l[6])                -- who accepted sees that he waits
    has_not(draw(2, "playing", s), l[6])
  end
  view.language(nil)
  has(draw(1, "waiting"), LANGS[3][2])
end)

case("the winner stays on the screen when the other leaves, and A is offered only when it counts", function()
  view.language("en")
  local s = sim.new()
  s.phase, s.winner, s.games, s.timer = sim.OVER, 1, { 3, 0 }, sim.TUNE.again_after
  has_not(draw(1, "playing", s), "Play again")
  s.timer = s.timer + 1
  has(draw(1, "playing", s), "Play again")
  for _, state in ipairs({ "lost", "ended" }) do
    local text = draw(1, state, s)
    has(text, "You won!"); has(text, "The other console left"); has_not(text, "Play again")
  end
end)

case("both screens tell the same winner", function()
  view.language("en")
  local s = sim.new()
  s.phase, s.winner, s.games = sim.OVER, 2, { 1, 3 }
  has(draw(1, "playing", s), "GA36 won"); has(draw(2, "playing", s), "You won!")
end)

case("the line of measures is hidden, shown with Select, and always shown with a difference", function()
  view.language("en")
  local s = sim.new()
  has_not(draw(1, "playing", s), "round trip")
  local text = draw(1, "playing", s, { show = true })
  has(text, "round trip 12 ms"); has(text, "waited 500 ms"); has(text, "checks 7"); has(text, "differences 0")
  local stats = { started = 1, hashes = 7, desync = 2, rtt = 0, wait = 0 }
  has(draw(1, "playing", s, { stats = stats }), "differences 2")
end)
