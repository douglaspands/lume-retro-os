-- The rules of Lume Tennis (openspec: lume-tennis, spec and design D3 to D5), played through the
-- buttons. A test places the players and the score; the ball is always hit by the game itself.
package.path = arg[0]:match("^(.*/)") .. "?.lua;" .. package.path
local h = require("harness")
local sim = require("sim")
local bot = require("bot")
local case, eq, ok = h.case, h.eq, h.ok

local U = sim.U
local A, B, X, LEFT, RIGHT, UP, DOWN = sim.A, sim.B, sim.X, sim.LEFT, sim.RIGHT, sim.UP, sim.DOWN
local STROKES = { A, B, X }
-- the numbers of design.md, written again here on purpose
local HALF_WIDTH, HALF_LENGTH, SERVICE, NET = 5.5 * U, 11.9 * U, 6.4 * U, 1.1 * U
local REACH, EARLY, WHIFF, WINDOW = 1.6 * U, 20, 20, 12
local POINT_PAUSE, AGAIN_AFTER = 90, 60

local function both(who, mine, other)
  if who == 1 then return mine, other or 0 end
  return other or 0, mine
end

local function press(s, who, bits, other) sim.step(s, both(who, bits, other)) end

local function idle(s, frames) for _ = 1, frames do sim.step(s, 0, 0) end end

local function until_phase(s, phase, most)
  for _ = 1, most or 600 do
    if s.phase == phase then return end
    sim.step(s, 0, 0)
  end
  ok(s.phase == phase, "phase " .. phase .. " never came, it is " .. s.phase)
end

-- a match with this server and score, the players in their places for the serve
local function setup(server, p1, p2, g1, g2)
  local s = sim.new()
  s.server = server or 1
  s.pts[1], s.pts[2], s.games[1], s.games[2] = p1 or 0, p2 or 0, g1 or 0, g2 or 0
  s.phase, s.timer, s.won = sim.POINT, 0, 1
  until_phase(s, sim.SERVE, POINT_PAUSE + 1)
  eq(s.server, server or 1, "server")
  sim.step(s, 0, 0)
  return s
end

-- frames from the toss to the highest point of the ball
local APEX = (function()
  local s = sim.new()
  sim.step(s, 0, 0)
  sim.step(s, A, 0)
  local top, at = s.b.z, 0
  for i = 1, 200 do
    sim.step(s, 0, 0)
    if s.phase ~= sim.TOSS then break end
    if s.b.z > top then top, at = s.b.z, i end
  end
  return at
end)()

-- toss, and hit `late` frames after the highest point; bits: the stroke and the aim
local function serve(s, bits, late)
  local who = s.server
  press(s, who, A)
  eq(s.phase, sim.TOSS, "phase after the toss")
  idle(s, APEX + (late or 0) - 1)
  press(s, who, bits or A)
end

local function away(s, who) s.p[who].x, s.p[who].y = sim.dir(who) * -7 * U, -sim.dir(who) * 13.9 * U end

local function first_bounce(s, most)
  for _ = 1, most or 400 do
    if s.bounces > 0 or s.phase ~= sim.PLAY then return end
    sim.step(s, 0, 0)
  end
  error("the ball never bounced")
end

-- who gets the point by the serve alone: a double fault, or a serve nobody returns
local function win_point(s, who)
  until_phase(s, sim.SERVE)
  sim.step(s, 0, 0)
  if s.server == who then
    serve(s, A)
    for _ = 1, 400 do
      if s.phase ~= sim.PLAY then break end
      away(s, 3 - who)
      sim.step(s, 0, 0)
    end
  else
    for _ = 1, 2 do
      until_phase(s, sim.SERVE)
      sim.step(s, 0, 0)
      serve(s, A, -WINDOW - 5)
    end
  end
  ok(s.phase == sim.POINT or s.phase == sim.OVER, "the point did not end")
  eq(s.won, who, "winner of the point")
end

-- the ball of the server coming to the other player, who stands on its path (offset: metres to
-- his right of it). Calls back every frame before the step; answers the state when he meets it.
local function rally(who, y, stroke)
  local s = setup(3 - who)
  serve(s, stroke or A)
  eq(s.phase, sim.PLAY, "phase after the serve")
  s.p[who].y = -sim.dir(who) * (y or 12.4) * U
  return s
end

local function place(s, who, offset, y)
  local d = sim.dir(who)
  s.p[who].y = -d * (y or 12.4) * U
  local x = sim.meet(s, who, s.p[who].y)
  if x then s.p[who].x = x + d * math.floor((offset or 0) * U) end
end

-- frames until the coming ball crosses the line of `who`
local function crossing(s, who, y)
  local t, line = h.copy(s), -sim.dir(who) * (y or 12.4) * U
  for i = 1, 400 do
    t.p[who].x, t.p[who].y = 6.9 * U * (t.b.x > 0 and -1 or 1), line
    local old = t.b.y
    sim.step(t, 0, 0)
    if (old - line) * sim.dir(who) > 0 and (t.b.y - line) * sim.dir(who) <= 0 then return i end
  end
  error("the ball never came")
end

-- `who` answers the serve (made with `served`) with these buttons, the stroke going down `early`
-- frames before. Up and Down also walk, so they are held only from the frame of the ball on; going
-- back, he meets it a frame or two later.
local function answer(who, bits, early, offset, y, served)
  local s = rally(who, y, served)
  local stroke = bits >= X and X or bits >= B and B or A
  local aim = bits - stroke
  local side = aim % 4
  local n = crossing(s, who, y)
  for i = 1, n do
    place(s, who, offset, y)
    press(s, who, (i < n and side or aim) + (i == n - (early or 0) and stroke or 0))
    if i < n then eq(s.hitter, 3 - who, "hitter before the ball arrives") end
  end
  for _ = 1, 3 do
    if s.p[who].shot > 0 and s.hitter ~= who then press(s, who, aim) end
  end
  return s
end

local function mark(s)
  local x, y = sim.mark(s)
  ok(x and y, "no mark of the bounce")
  return x, y
end

-- the match -------------------------------------------------------------------------------------

case("the centre serves first, at love, both behind their own half", function()
  local s = sim.new()
  eq(s.server, 1, "server"); eq(s.phase, sim.SERVE, "phase")
  ok(s.p[1].y < 0 and s.p[2].y > 0, "sides")
  eq(s.pts[1] + s.pts[2] + s.games[1] + s.games[2] + s.total[1] + s.total[2], 0, "score")
end)

case("a game counts 15, 30, 40 and game", function()
  for who = 1, 2 do
    local s = setup(1)
    for n = 1, 3 do
      win_point(s, who)
      eq(s.pts[who], n, "points"); eq(s.pts[3 - who], 0, "points of the other")
      eq(s.games[who], 0, "games")
    end
    win_point(s, who)
    eq(s.games[who], 1, "games"); eq(s.games[3 - who], 0, "games of the other")
    eq(s.total[who], 4, "total")
    until_phase(s, sim.SERVE)
    eq(s.pts[1] + s.pts[2], 0, "points of the new game")
  end
end)

case("the point after 40-40 decides the game, for either player", function()
  for who = 1, 2 do
    for server = 1, 2 do
      local s = setup(server, 3, 3)
      win_point(s, who)
      eq(s.games[who], 1, "games"); eq(s.games[3 - who], 0, "games of the other")
    end
  end
end)

case("40-30 to 40-40 does not end the game", function()
  local s = setup(1, 3, 2)
  win_point(s, 2)
  eq(s.pts[1], 3, "points"); eq(s.pts[2], 3, "points"); eq(s.games[1] + s.games[2], 0, "games")
end)

case("the server changes at every game and only then", function()
  local s = setup(1)
  for game = 1, 4 do
    local server = s.server
    eq(server, game % 2 == 1 and 1 or 2, "server of game " .. game)
    local winner = game % 2 == 1 and 1 or 2      -- 1-0, 1-1, 2-1, 2-2
    for _ = 1, 4 do
      until_phase(s, sim.SERVE)
      eq(s.server, server, "server inside the game")
      win_point(s, winner)
    end
    until_phase(s, sim.SERVE)
  end
  eq(s.games[1], 2, "games"); eq(s.games[2], 2, "games")
end)

case("the third game wins the match, not the second", function()
  for who = 1, 2 do
    local s = setup(1, 0, 0)
    for n = 1, 12 do
      eq(s.winner, 0, "winner before the third game"); ok(s.phase ~= sim.OVER, "over too early")
      win_point(s, who)
      eq(s.total[who], n, "total")
    end
    eq(s.winner, who, "winner"); eq(s.games[who], 3, "games")
    until_phase(s, sim.OVER, POINT_PAUSE + 1)
    idle(s, 1000)
    eq(s.phase, sim.OVER, "the end stays"); eq(s.winner, who, "winner")
  end
end)

case("the notice of a point lasts 90 frames", function()
  local s = setup(1)
  win_point(s, 1)
  local n = 0
  while s.phase == sim.POINT do sim.step(s, 0, 0); n = n + 1; ok(n < 500, "never ends") end
  ok(math.abs(n - POINT_PAUSE) <= 1, "lasted " .. n)
  eq(s.phase, sim.SERVE, "phase")
end)

-- the serve -------------------------------------------------------------------------------------

case("the server stands right on even points and left on odd ones, behind the line", function()
  for server = 1, 2 do
    for points = 0, 6 do
      local s = setup(server, math.min(points, 3), points - math.min(points, 3))
      local p, d = s.p[server], sim.dir(server)
      ok(p.x * d * (points % 2 == 0 and 1 or -1) > 0, "side with " .. points .. " points")
      ok(-p.y * d >= HALF_LENGTH, "behind the line")
    end
  end
end)

case("a serve at the highest point lands in the diagonal box, over the net", function()
  for server = 1, 2 do
    for odd = 0, 1 do
      for _, stroke in ipairs(STROKES) do
        for _, aim in ipairs({ 0, LEFT, RIGHT }) do
          for _, late in ipairs({ -4, 0, 4 }) do
            local s = setup(server, odd, 0)
            local d, side = sim.dir(server), odd == 0 and 1 or -1
            serve(s, stroke + aim, late)
            eq(s.phase, sim.PLAY, "phase after the serve")
            local x, y = mark(s)
            ok(x * d * side <= 0 and math.abs(x) <= HALF_WIDTH, "x outside the box: " .. x / U)
            ok(y * d > 0 and y * d <= SERVICE, "y outside the box: " .. y / U)
            away(s, 3 - server)
            local over
            while s.bounces == 0 and s.phase == sim.PLAY do
              local old = s.b.y
              sim.step(s, 0, 0)
              if old * d < 0 and s.b.y * d >= 0 then over = s.b.z end
            end
            ok(over and over > NET, "not over the net")
            eq(s.phase, sim.PLAY, "the good serve is in play")
            eq(s.fault, 0, "faults")
          end
        end
      end
    end
  end
end)

case("the aim of the serve chooses the side on the server's own screen", function()
  for server = 1, 2 do
    local at = {}
    for _, aim in ipairs({ LEFT, 0, RIGHT }) do
      local s = setup(server)
      serve(s, A + aim)
      at[#at + 1] = mark(s) * sim.dir(server)
    end
    ok(at[1] < at[2] and at[2] < at[3], "left, none, right are not in this order")
  end
end)

case("the serve can be hit 12 frames from the highest point and not 13", function()
  for server = 1, 2 do
    for _, late in ipairs({ -WINDOW, WINDOW }) do
      local s = setup(server)
      serve(s, A, late)
      eq(s.phase, sim.PLAY, "hit at " .. late)
      eq(s.hitter, server, "hitter")
    end
    for _, late in ipairs({ -WINDOW - 1, WINDOW + 1 }) do
      local s = setup(server)
      serve(s, A, late)
      eq(s.phase, sim.FAULT, "hit at " .. late)
      eq(s.total[1] + s.total[2], 0, "a first fault gives no point")
    end
  end
end)

case("near the limit of the window the serve leaves the box, and that is a fault", function()
  local x0, y0 = mark((function() local s = setup(1); serve(s, A); return s end)())
  local out = 0
  for _, late in ipairs({ -WINDOW, WINDOW }) do
    for _, aim in ipairs({ LEFT, RIGHT }) do
      local s = setup(1)
      serve(s, A + aim, late)
      local x, y = sim.mark(s)
      ok(x ~= x0 or y ~= y0, "the target did not move")
      if s.phase == sim.PLAY then
        for _ = 1, 300 do
          if s.phase ~= sim.PLAY or s.bounces > 0 then break end
          sim.step(s, 0, 0)
        end
      end
      if s.phase == sim.FAULT then out = out + 1 end
    end
  end
  ok(out > 0, "no late or early serve was a fault")
end)

case("two faults in a row give the point to the other, one does not", function()
  for server = 1, 2 do
    local s = setup(server)
    serve(s, A, -WINDOW - 5)
    eq(s.fault, 1, "faults")
    until_phase(s, sim.SERVE)
    eq(s.server, server, "the same server"); eq(s.total[1] + s.total[2], 0, "points")
    sim.step(s, 0, 0)
    serve(s, A, -WINDOW - 5)
    eq(s.won, 3 - server, "winner of the point"); eq(s.pts[3 - server], 1, "points")
    eq(s.pts[server], 0, "points of the server")
    until_phase(s, sim.SERVE)
    eq(s.fault, 0, "faults of the next point")
  end
end)

case("a good second serve cleans the first fault", function()
  local s = setup(1)
  serve(s, A, -WINDOW - 5)
  until_phase(s, sim.SERVE)
  sim.step(s, 0, 0)
  serve(s, A)
  for _ = 1, 400 do
    if s.phase ~= sim.PLAY then break end
    away(s, 2)
    sim.step(s, 0, 0)
  end
  eq(s.won, 1, "winner")
  until_phase(s, sim.SERVE)
  sim.step(s, 0, 0)
  serve(s, A, -WINDOW - 5)
  eq(s.phase, sim.FAULT, "one fault in the new point")
end)

case("a toss left to fall is not a fault", function()
  for server = 1, 2 do
    local s = setup(server)
    for _ = 1, 3 do
      press(s, server, X)
      eq(s.phase, sim.TOSS, "tossed with X")
      until_phase(s, sim.SERVE, 200)
      eq(s.fault, 0, "faults"); eq(s.total[1] + s.total[2], 0, "points")
      sim.step(s, 0, 0)
    end
  end
end)

case("only the server can toss, and the first press only tosses", function()
  local s = setup(1)
  for _, stroke in ipairs(STROKES) do
    sim.step(s, 0, stroke); sim.step(s, 0, 0)
    eq(s.phase, sim.SERVE, "phase")
  end
  for _ = 1, 20 do sim.step(s, A, 0) end          -- held: it is one press
  eq(s.phase, sim.TOSS, "phase with the button held")
end)

case("the server stays behind the line until he hits", function()
  for server = 1, 2 do
    local s = setup(server)
    for _ = 1, 120 do
      press(s, server, UP)
      ok(-s.p[server].y * sim.dir(server) >= HALF_LENGTH, "stepped in")
    end
    press(s, server, A + UP)
    while s.phase == sim.TOSS do
      ok(-s.p[server].y * sim.dir(server) >= HALF_LENGTH, "stepped in during the toss")
      press(s, server, UP)
    end
  end
end)

case("the serve cannot be volleyed", function()
  for who = 1, 2 do
    local s = rally(who, 4)
    while s.bounces == 0 and s.phase == sim.PLAY do
      s.p[who].x, s.p[who].y = s.b.x, -sim.dir(who) * 4 * U
      press(s, who, s.frame % 2 == 0 and A or 0)
      eq(s.hitter, 3 - who, "hitter")
    end
    eq(s.bounces, 1, "bounces")
  end
end)

case("a ball that is not a serve can be volleyed", function()
  for who = 1, 2 do
    local s = answer(3 - who, A + UP)
    eq(s.hitter, 3 - who, "the answer")
    for _ = 1, 200 do
      if s.hitter == who or s.phase ~= sim.PLAY then break end
      eq(s.bounces, 0, "bounces")
      place(s, who, 0, 6)
      press(s, who, s.frame % 2 == 0 and A or 0)
    end
    eq(s.hitter, who, "hitter")
  end
end)

-- strokes and aim -------------------------------------------------------------------------------

case("the D-pad chooses the side and the depth, on the player's own screen", function()
  for who = 1, 2 do
    local d = sim.dir(who)
    for _, stroke in ipairs(STROKES) do
      local function target(aim)
        local s = answer(who, stroke + aim)
        eq(s.hitter, who, "hitter")
        local x, y = mark(s)
        ok(math.abs(x) <= HALF_WIDTH and y * d > 0 and y * d <= HALF_LENGTH, "a clean stroke goes in")
        return x * d, y * d
      end
      local xl, yl = target(LEFT)
      local xr = target(RIGHT)
      local x0, y0 = target(0)
      local _, yu = target(UP)
      local _, yd = target(DOWN)
      ok(xl < -U and xr > U, "left " .. xl / U .. ", right " .. xr / U)
      ok(xl < x0 and x0 < xr, "no aim goes between them")
      ok(yd < y0 and y0 < yu, "short, middle, deep: " .. yd / U .. " " .. y0 / U .. " " .. yu / U)
      eq(yl, y0, "the side does not change the depth")
      local x, y = target(LEFT + UP)
      eq(x, xl, "diagonal x"); eq(y, yu, "diagonal y")
    end
  end
end)

-- frames to the bounce, the highest point, and the x path after the bounce
local function flight(s, who)
  local frames, top = 0, 0
  while s.bounces == 0 do
    away(s, 3 - who)
    sim.step(s, 0, 0)
    frames, top = frames + 1, math.max(top, s.b.z)
    ok(frames < 400 and s.phase == sim.PLAY, "no bounce")
  end
  return frames, top
end

case("A is fast and low, X is slow and high, B between them", function()
  for who = 1, 2 do
    local fa, ta = flight(answer(who, A), who)
    local fb = flight(answer(who, B), who)
    local fx, tx = flight(answer(who, X), who)
    ok(fa < fb and fb < fx, "frames " .. fa .. " " .. fb .. " " .. fx)
    ok(tx > ta + U, "heights " .. ta / U .. " " .. tx / U)
  end
end)

case("only B turns aside after the bounce", function()
  for who = 1, 2 do
    for i, stroke in ipairs(STROKES) do
      local s = answer(who, stroke + LEFT)
      local x0, y0 = s.b.x, s.b.y
      flight(s, who)
      local x1, y1 = s.b.x, s.b.y
      for _ = 1, 15 do away(s, 3 - who); sim.step(s, 0, 0) end
      eq(s.bounces, 1, "bounces")
      -- how far the path leaves the line it came by
      local aside = math.abs((s.b.x - x1) - (x1 - x0) * (s.b.y - y1) / (y1 - y0))
      if i == 2 then ok(aside > 0.3 * U, "the spin turned " .. aside / U)
      else ok(aside < 0.05 * U, "stroke " .. i .. " turned " .. aside / U) end
    end
  end
end)

case("a press up to 20 frames early hits the same ball as one in time", function()
  for who = 1, 2 do
    for _, bits in ipairs({ A + LEFT, B + UP, X + RIGHT + UP }) do
      local x0, y0 = mark(answer(who, bits, 0))
      for _, early in ipairs({ 1, 7, EARLY - 1, EARLY }) do
        local s = answer(who, bits, early)
        eq(s.hitter, who, "hitter, " .. early .. " frames early")
        local x, y = mark(s)
        eq(x, x0, "x " .. early .. " frames early"); eq(y, y0, "y " .. early .. " frames early")
      end
    end
  end
end)

-- found by the review of 2.3: walking back while aiming short outran the ball
case("a press up to 20 frames early meets every coming ball, whatever the D-pad aims", function()
  for who = 1, 2 do
    for _, served in ipairs({ A, B, X }) do
      local y = served == X and 9 or nil     -- a lob serve dies before the baseline
      local n = crossing(rally(who, y, served), who, y)
      for aim = 0, 15 do
        for early = 1, EARLY do
          local s = rally(who, y, served)
          for i = 1, n + 1 do
            if i < n - early then place(s, who, 0, y) end
            if s.hitter ~= who then press(s, who, (i >= n - early and aim or 0) + (i == n - early and A or 0)) end
          end
          eq(s.hitter, who, "hitter: serve " .. served .. ", D-pad " .. aim .. ", " .. early .. " frames early")
        end
      end
    end
  end
end)

case("a press 21 frames early, or after the ball, meets nothing", function()
  for who = 1, 2 do
    local s = answer(who, A, EARLY + 1)
    eq(s.hitter, 3 - who, "hitter, too early")
    s = answer(who, A, -1)                         -- not pressed yet
    eq(s.hitter, 3 - who, "hitter, not pressed")
    press(s, who, A)
    idle(s, 5)
    eq(s.hitter, 3 - who, "hitter, too late")
  end
end)

case("the reach is 1.6 m to each side", function()
  for who = 1, 2 do
    for _, side in ipairs({ -1, 1 }) do
      eq(answer(who, A, 0, side * 1.55).hitter, who, "inside the reach")
      eq(answer(who, A, 0, side * 1.7).hitter, 3 - who, "outside the reach")
    end
  end
end)

case("no error up to half of the reach, and it grows from there", function()
  for who = 1, 2 do
    for _, side in ipairs({ -1, 1 }) do
      local x0, y0 = mark(answer(who, A))
      local before = 0
      for _, offset in ipairs({ 0.3, 0.75, 1.0, 1.25, 1.5 }) do
        local x, y = mark(answer(who, A, 0, side * offset))
        local miss = math.abs(x - x0) + math.abs(y - y0)
        if offset <= 0.8 then eq(miss, 0, "miss at " .. offset)
        else ok(miss > before, "miss at " .. offset .. " did not grow"); before = miss end
      end
    end
  end
end)

case("a whiff moves the racket and leaves the ball as it was", function()
  for who = 1, 2 do
    local s = rally(who)
    away(s, who)
    local t = h.copy(s)
    press(s, who, A); press(t, who, 0)
    local swung = false
    for _ = 1, 40 do
      sim.step(s, 0, 0); sim.step(t, 0, 0)
      swung = swung or s.p[who].swing > 0
      eq(h.differs(s.b, t.b), nil, "the ball")
    end
    ok(swung, "no movement of the racket")
  end
end)

case("after a whiff there is no new stroke for 20 frames, but he walks", function()
  for who = 1, 2 do
    -- the first press is lost EARLY frames later; the second one comes `after` frames from then
    local function second(after)
      local s = rally(who)
      local n = crossing(s, who)
      local first = n - 2 - EARLY - after
      ok(first > 0, "the ball comes too soon for this test")
      for i = 1, n do
        place(s, who)
        press(s, who, (i == first or i == n - 2) and A or 0)
      end
      return s.hitter
    end
    eq(second(5), 3 - who, "hitter with the racket still locked")
    eq(second(WHIFF + 3), who, "hitter after the lock")
    local s = rally(who)
    s.p[who].x = 0
    press(s, who, A)
    idle(s, EARLY + 2)
    local x = s.p[who].x
    press(s, who, RIGHT)
    ok((s.p[who].x - x) * sim.dir(who) > 0, "he does not walk during the lock")
  end
end)

-- the ball --------------------------------------------------------------------------------------

case("the second bounce is the point of who hit last", function()
  for who = 1, 2 do
    local s = answer(who, A)
    for _ = 1, 400 do
      if s.phase ~= sim.PLAY then break end
      away(s, 3 - who)
      sim.step(s, 0, 0)
    end
    eq(s.won, who, "winner of the point"); eq(s.total[who], 1, "total"); eq(s.total[3 - who], 0, "total")
  end
end)

case("a ball out is the point of the other, and the line is in", function()
  for who = 1, 2 do
    local d = sim.dir(who)
    for _, c in ipairs({ { HALF_WIDTH, 8 * U, true }, { HALF_WIDTH + 1, 8 * U, false },
                         { -HALF_WIDTH, 8 * U, true }, { -HALF_WIDTH - 1, 8 * U, false },
                         { 0, HALF_LENGTH, true }, { 0, HALF_LENGTH + 1, false } }) do
      local s = answer(who, A)
      s.b.x1, s.b.y1 = math.floor(c[1]), math.floor(c[2]) * d
      for _ = 1, 200 do
        if s.bounces > 0 then break end
        away(s, 3 - who)
        sim.step(s, 0, 0)
      end
      if c[3] then
        eq(s.phase, sim.PLAY, "on the line"); eq(s.total[1] + s.total[2], 0, "points")
      else
        -- the bounce outside ends the point at once
        eq(s.won, 3 - who, "winner of the point"); eq(s.total[3 - who], 1, "total")
      end
    end
  end
end)

case("a wide stroke at the end of the reach can go out by itself", function()
  for who = 1, 2 do
    local outs = 0
    for _, side in ipairs({ -1, 1 }) do
      for _, aim in ipairs({ LEFT, RIGHT }) do
        local s = answer(who, A + aim, 0, side * 1.45)
        if math.abs((mark(s))) > HALF_WIDTH then
          outs = outs + 1
          for _ = 1, 200 do
            if s.phase ~= sim.PLAY then break end
            away(s, 3 - who)
            sim.step(s, 0, 0)
          end
          eq(s.won, 3 - who, "winner of the point")
        end
      end
    end
    ok(outs > 0, "nothing went out")
  end
end)

case("the ball bounces exactly on its mark, and the mark goes away", function()
  local bounced = 0
  for seed = 1, 4 do
    local s, one, two = sim.new(), h.masher(seed), h.masher(seed + 50)
    local x, y, hits
    for _ = 1, 20000 do
      local before = s.bounces
      -- one player as the bot, the other pressing anything: good and bad balls
      sim.step(s, seed % 2 == 0 and one() or bot.buttons(s, 1), seed % 2 == 0 and bot.buttons(s, 2) or two())
      if s.phase == sim.PLAY then
        if s.bounces == 0 then
          local mx, my = mark(s)
          if hits == s.hits and x then eq(mx, x, "the mark moved"); eq(my, y, "the mark moved") end
          x, y, hits = mx, my, s.hits
        elseif before == 0 and x then
          eq(s.b.x, x, "x of the bounce"); eq(s.b.y, y, "y of the bounce"); eq(s.b.z, 0, "height")
          eq(sim.mark(s), nil, "the mark after the bounce")
          bounced, x = bounced + 1, nil
        end
      else x = nil end
    end
  end
  ok(bounced > 100, "only " .. bounced .. " bounces")
end)

case("a ball into the net is the point of the other, or a fault in a serve", function()
  for who = 1, 2 do
    local d = sim.dir(who)
    -- a flight with no height above the straight line from the ground
    local s = answer(who, A)
    s.b.z0, s.b.lift = math.floor(0.5 * U), 0
    for _ = 1, 200 do
      if s.phase ~= sim.PLAY then break end
      away(s, 3 - who)
      sim.step(s, 0, 0)
      ok(s.phase ~= sim.PLAY or s.b.y * d <= 0, "the ball went through the net")
    end
    eq(s.won, 3 - who, "winner of the point")
    s = setup(who)
    serve(s, A)
    s.b.z0, s.b.lift = math.floor(0.5 * U), 0
    for _ = 1, 200 do
      if s.phase ~= sim.PLAY then break end
      sim.step(s, 0, 0)
    end
    eq(s.phase, sim.FAULT, "a serve into the net"); eq(s.total[1] + s.total[2], 0, "points")
  end
end)

case("a lob passes over who is up to 4 m from the net", function()
  for who = 1, 2 do
    local d, other, low, high = sim.dir(who), 3 - who, 0, 0
    -- where he hits from, how far the ball is from him (which moves the target), the serve he gets
    for _, c in ipairs({ { 12.4, 0, A }, { 12.4, 1.45, A }, { 13.9, 0, A }, { 9, 0, A }, { 9, -1.45, A },
                         { 12.6, 1.45, B }, { 12.6, -1.45, B }, { 12.6, 0, B }, { 7, 0, A } }) do
      local from = c[1]
      for _, aim in ipairs({ 0, LEFT, RIGHT, UP, DOWN, LEFT + DOWN, RIGHT + UP }) do
        local function lob() return answer(who, X + aim, 0, c[2], from, c[3]) end
        local s = lob()
        eq(s.hitter, who, "hitter of the lob from " .. from .. ", " .. c[2] .. " away, aim " .. aim)
        if s.b.z < 0.6 * U then low = low + 1 else high = high + 1 end
        while s.bounces == 0 do
          away(s, other)
          sim.step(s, 0, 0)
          local y = s.b.y * d
          if y >= 0.8 * U and y <= 4 * U then ok(s.b.z > 2.6 * U, "height " .. s.b.z / U .. " at " .. y / U) end
        end
        ok(s.b.y * d > 4 * U, "the lob fell on him")
        -- and he cannot hit it
        for _, near in ipairs({ 1, 2.5, 4 }) do
          s = lob()
          while s.bounces == 0 and s.phase == sim.PLAY do
            place(s, other, 0, near)
            press(s, other, s.frame % 24 == 0 and A or 0)
            eq(s.hitter, who, "hitter with the other at " .. near)
          end
        end
      end
    end
    ok(low > 3 and high > 3, "not both low and high balls: " .. low .. " " .. high)
  end
end)

case("a strong ball does not pass over who is near the net", function()
  local s = answer(2, A)
  local n = crossing(s, 1, 3)
  for i = 1, n do place(s, 1, 0, 3); press(s, 1, i == n - 3 and A or 0) end
  eq(s.hitter, 1, "hitter")
end)

-- the two sides ---------------------------------------------------------------------------------

case("the D-pad moves each player the same way on his own screen", function()
  for _, c in ipairs({ { RIGHT, 1, 0 }, { LEFT, -1, 0 }, { UP, 0, 1 }, { DOWN, 0, -1 } }) do
    local s = setup(1)
    -- in play, so nobody is held behind the line
    serve(s, A)
    local x1, y1, x2, y2 = s.p[1].x, s.p[1].y, s.p[2].x, s.p[2].y
    for _ = 1, 10 do sim.step(s, c[1], c[1]) end
    local dx1, dy1, dx2, dy2 = s.p[1].x - x1, s.p[1].y - y1, -(s.p[2].x - x2), -(s.p[2].y - y2)
    eq(dx1, dx2, "x"); eq(dy1, dy2, "y")
    ok(dx1 * c[2] > 0 or c[2] == 0 and dx1 == 0, "x goes to the wrong side")
    ok(dy1 * c[3] > 0 or c[3] == 0 and dy1 == 0, "y goes to the wrong side")
  end
end)

case("the same buttons on swapped sides give the mirrored match", function()
  local checked = 0
  for seed = 1, 6 do
    local s, t = setup(1), setup(2)
    local one, two = h.masher(seed), h.masher(seed + 100)
    for f = 1, 12000 do
      local a, b = one(), two()
      if seed > 3 then a, b = bot.buttons(s, 1), two() end
      sim.step(s, a, b); sim.step(t, b, a)
      eq(t.phase, s.phase, "phase at " .. f)
      for who = 1, 2 do
        eq(t.total[3 - who], s.total[who], "total at " .. f)
        eq(t.p[3 - who].x, -s.p[who].x, "x of the player at " .. f)
        eq(t.p[3 - who].y, -s.p[who].y, "y of the player at " .. f)
      end
      eq(t.b.x, -s.b.x, "x of the ball at " .. f); eq(t.b.y, -s.b.y, "y of the ball at " .. f)
      eq(t.b.z, s.b.z, "height of the ball at " .. f)
      if s.phase == sim.OVER then break end      -- the bot's serve is not mirrored by the score
      checked = checked + 1
    end
  end
  ok(checked > 10000, "only " .. checked .. " frames")
end)

case("each player stays in his own half", function()
  for seed = 1, 3 do
    local s, one, two = sim.new(), h.masher(seed), h.masher(seed + 9)
    for _ = 1, 8000 do
      sim.step(s, one(), two())
      ok(s.p[1].y < 0 and s.p[2].y > 0, "crossed the net")
    end
    for _ = 1, 400 do
      if s.phase ~= sim.PLAY then sim.step(s, bot.buttons(s, 1), bot.buttons(s, 2))
      else sim.step(s, UP, UP) end
      ok(s.p[1].y < 0 and s.p[2].y > 0, "crossed the net going up")
    end
  end
end)

-- playing again ---------------------------------------------------------------------------------

local function over(winner)
  local s = setup(1, winner == 1 and 3 or 0, winner == 2 and 3 or 0, winner == 1 and 2 or 0, winner == 2 and 2 or 0)
  win_point(s, winner)
  until_phase(s, sim.OVER, POINT_PAUSE + 1)
  return s
end

case("both press A at the end: a new match, the loser serves, the frames go on", function()
  for winner = 1, 2 do
    for first = 1, 2 do
      local s = over(winner)
      idle(s, AGAIN_AFTER + 1)
      press(s, first, A)
      idle(s, 30)
      eq(s.phase, sim.OVER, "one is not enough")
      eq(s.p[first].again, 1, "who accepted"); eq(s.p[3 - first].again, 0, "who did not")
      local frame, match = s.frame, s.match
      press(s, 3 - first, A)
      until_phase(s, sim.SERVE, 2)
      ok(s.frame > frame, "the frames went back"); eq(s.match, match + 1, "match")
      eq(s.server, 3 - winner, "server of the new match"); eq(s.winner, 0, "winner")
      eq(s.games[1] + s.games[2] + s.pts[1] + s.pts[2], 0, "score")
      eq(s.total[winner], 1, "the total goes on")
      eq(s.p[1].again + s.p[2].again, 0, "accepted again")
      idle(s, 10)
      eq(s.phase, sim.SERVE, "the A that accepted does not toss")
      -- and the new match is won by three games of its own
      for _ = 1, 11 do win_point(s, winner) end
      eq(s.winner, 0, "winner before the third game")
      win_point(s, winner)
      eq(s.winner, winner, "winner of the second match")
    end
  end
end)

case("one player pressing twice does not start the new match", function()
  local s = over(1)
  idle(s, AGAIN_AFTER + 1)
  for _ = 1, 5 do press(s, 1, A); idle(s, 5) end
  eq(s.phase, sim.OVER, "phase")
end)

case("an A held from before, or in the first 60 frames, does not accept", function()
  local s = over(1)
  for _ = 1, AGAIN_AFTER * 3 do sim.step(s, A, A) end
  eq(s.phase, sim.OVER, "held from before"); eq(s.p[1].again + s.p[2].again, 0, "accepted")
  s = over(1)
  for i = 1, AGAIN_AFTER - 2 do sim.step(s, i % 4 == 0 and A or 0, i % 4 == 2 and A or 0) end
  eq(s.phase, sim.OVER, "too soon"); eq(s.p[1].again + s.p[2].again, 0, "accepted too soon")
  idle(s, 5)
  sim.step(s, B, X)
  idle(s, 2)
  eq(s.phase, sim.OVER, "only A accepts"); eq(s.p[1].again + s.p[2].again, 0, "accepted by B or X")
  sim.step(s, A, A)
  until_phase(s, sim.SERVE, 2)
end)

-- the state -------------------------------------------------------------------------------------

case("the same buttons give the same hash, in matches played side by side", function()
  local function buttons(seed) return h.masher(seed), h.masher(seed + 1) end
  local s, t = sim.new(), sim.new()
  local a1, a2 = buttons(5)
  local hashes = {}
  for f = 1, 6000 do sim.step(s, a1(), a2()); hashes[f] = sim.hash(s) end
  local other = sim.new()                          -- a match with other buttons in between
  local b1, b2 = buttons(5)
  local c1, c2 = buttons(77)
  for f = 1, 6000 do
    sim.step(other, c1(), c2()); sim.step(t, b1(), b2())
    eq(sim.hash(t), hashes[f], "hash of frame " .. f)
  end
  ok(sim.hash(other) ~= sim.hash(t), "other buttons gave the same hash")
end)

case("a match goes on the same from a copy of its state: nothing is kept outside it", function()
  local s, one, two = sim.new(), h.masher(3), h.masher(4)
  for _ = 1, 40 do
    for _ = 1, 97 do sim.step(s, one(), two()) end
    local t = h.copy(s)
    local a, b = h.masher(s.frame), h.masher(s.frame + 1)
    local list = {}
    for i = 1, 60 do list[i] = { a(), b() }; sim.step(s, list[i][1], list[i][2]) end
    for i = 1, 60 do sim.step(t, list[i][1], list[i][2]) end
    eq(h.differs(s, t) or h.differs(t, s), nil, "the copy")
  end
end)

case("the hash covers every number of the state, and all are integers", function()
  local s, one = sim.new(), h.masher(8)
  local seen = {}
  for f = 1, 4000 do
    sim.step(s, one(), bot.buttons(s, 2))
    h.walk(s, function(t, k, path)
      local v = t[k]
      ok(type(v) == "number", path .. " is a " .. type(v))
      ok(v == math.floor(v) and math.abs(v) < 2 ^ 53, path .. " is not an integer: " .. tostring(v))
      seen[path] = true
    end)
    if f % 200 == 0 then
      local was = sim.hash(s)
      eq(sim.hash(s), was, "the hash changes the state")
      h.walk(s, function(t, k, path)
        local v = t[k]
        for _, new in ipairs({ v + 1, v - 1, v + 65536 }) do
          t[k] = new
          ok(sim.hash(s) ~= was, path .. " is not in the hash")
        end
        t[k] = v
      end)
    end
  end
  for _, path in ipairs({ "server", "p.1.prev", "p.2.prev", "p.1.shot", "p.2.shot", "p.1.again", "p.2.again",
                          "frame", "fault", "b.x", "pts.1", "games.2" }) do
    ok(seen[path], path .. " is not in the state")
  end
end)

case("no global of sim.lua and no clock or chance in it", function()
  local f = assert(io.open(arg[1] .. "/sim.lua"))
  local text = f:read("*a"):gsub("%-%-[^\n]*", "")
  f:close()
  for _, word in ipairs({ "math%.random", "math%.sin", "math%.cos", "os%.", "[^i]pairs%(", "love%." }) do
    ok(not text:find(word), "sim.lua uses " .. word)
  end
end)

-- the bot ---------------------------------------------------------------------------------------

case("two bots play whole matches, with points of both and games of both", function()
  local s = sim.new()
  local first, score = nil, {}
  for f = 1, 60000 do
    sim.step(s, bot.buttons(s, 1), bot.buttons(s, 2))
    if s.winner ~= 0 and not first then
      first = f
      ok(s.total[1] > 0 and s.total[2] > 0, "one of them did not score")
      eq(s.games[s.winner], 3, "games of the winner")
    end
    score[s.match] = true
  end
  ok(first, "no match came to an end")
  local matches = 0
  for _ in pairs(score) do matches = matches + 1 end
  ok(matches >= 2, "the bots did not play again")
end)

case("the bot only reads the state, and answers the same twice", function()
  local s = sim.new()
  for _ = 1, 5000 do
    local was = sim.hash(s)
    local a, b = bot.buttons(s, 1), bot.buttons(s, 2)
    eq(bot.buttons(s, 1), a, "second answer"); eq(bot.buttons(s, 2), b, "second answer")
    eq(sim.hash(s), was, "the bot changed the state")
    sim.step(s, a, b)
  end
end)

case("Right moves both players before a serve, which the invitation test reads", function()
  local s = sim.new()
  local function across(who) return math.floor(s.p[who].x * sim.dir(who) * 100 / U + 0.5) end
  h.tell("across_start", across(1) .. ":" .. across(2))
  for _ = 1, 24 do sim.step(s, RIGHT, RIGHT) end
  idle(s, 600)                                     -- nobody tosses: they stay where they went
  h.tell("across_after", across(1) .. ":" .. across(2))
end)

h.tell("rules", sim.RULES)
