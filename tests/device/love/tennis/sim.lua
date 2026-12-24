-- Lume Tennis: the whole game in integers, with no love.* and no clock (runs in plain luajit).
--
-- World: x across, y along the court (the net at 0), z up, in 1/65536 of a metre (sim.U). Player 1
-- is the centre of the match and plays in y < 0; player 2 is the member and plays in y > 0. "Local"
-- is the view from behind a player: x to his right, y growing towards the other side; for player 2
-- both are the world's with the sign changed (sim.dir).
--
-- Public interface:
--   sim.RULES                     version of the rules: raise it with ANY change of this file
--   sim.new()                     -> state, player 1 about to serve
--   sim.step(state, bits1, bits2) one frame (1/60 s) with the buttons held by each player
--   sim.hash(state)               -> integer over every field of the state
--   sim.mark(state)               -> x, y where the ball in play is going to bounce, or nil
--   sim.meet(state, who, y)       -> x where the coming ball crosses the line y of player `who`
--   sim.dir(who)                  -> 1 or -1; sim.side(state) -> 1 serve from the right, -1 left
--   sim.TUNE                      the numbers below, in metres and frames
--   buttons: sim.LEFT RIGHT UP DOWN A B X (bits); strokes count when the button goes down
--   phases (state.phase): sim.SERVE TOSS PLAY FAULT POINT OVER
-- State: frame, match, phase, timer (frames in this phase), server, fault, pts[2] (0..3 = 0 15 30
-- 40), games[2], total[2] (points since the start), won (who won the last point), game_won,
-- winner (of the match, 0 = none), hitter, kind, serving, bounces, hits (strokes of this point),
-- b (the ball: x y z and its path), p[2] (x y prev shot age lock swing run again).

local bit = require("bit")

local TUNE = {
  -- court
  half_width = 5.5, half_length = 11.9, service = 6.4, net = 1.1, net_over = 0.6,
  -- players
  speed = 6.5,                   -- metres a second
  reach = 1.6, reach_high = 2.6, -- to each side, and up
  wall_x = 7.0, back = 14.0, front = 0.8, home = 12.4,
  early = 20,                    -- a stroke pressed up to this many frames before is kept
  whiff = 20,                    -- frames without a new stroke after one that met nothing
  swing = 12,                    -- frames the racket is seen moving
  -- strokes: speed (m/s) to the bounce; after it, `after` metres in `last` frames up to `peak`
  -- metres; `curve` metres aside at the second bounce; `over` = least height above the net
  [1] = { speed = 22, last = 54, peak = 1.0, after = 11.5, curve = 0, over = 1.3 },
  [2] = { speed = 17, last = 50, peak = 0.9, after = 8.0, curve = 2.6, over = 1.6 },
  [3] = { speed = 11.5, last = 80, peak = 2.2, after = 7.0, curve = 0, over = 2.9 },
  shortest = 16,                 -- the fewest frames of a flight
  half_gravity = 4.9,
  aim_x = 3.9, deep = 10.3, middle = 8.4, short = 5.2, lob_deep = 10.6, lob_middle = 9.6, lob_short = 7.5,
  lob_until = 4.0,               -- a lob is out of reach of who is this close to the net
  miss_x = 3.5, miss_y = 3.0,    -- metres off the target for each metre beyond half the reach
  low_ball = 0.6,                -- below it the miss is short, above it long
  -- serve
  serve_x = 1.2, serve_min = 0.3, serve_max = 4.8, hand_x = 0.35, hand_z = 1.4, toss = 1.75,
  toss_top = 36, toss_window = 12, toss_clean = 6, -- frames
  box_x = 2.75, box_aim = 1.9, box_y = 5.3, off_x = 0.2, off_y = 0.3, receive_x = 2.75,
  -- match
  points_pause = 90, fault_pause = 45, again_after = 60, games = 3,
}

local U = 65536
local sim = { RULES = 2, U = U, TUNE = TUNE,
              LEFT = 1, RIGHT = 2, UP = 4, DOWN = 8, A = 16, B = 32, X = 64,
              SERVE = 1, TOSS = 2, PLAY = 3, FAULT = 4, POINT = 5, OVER = 6 }

local function m(metres) return math.floor(metres * U + 0.5) end

-- LuaJIT has no //; rounding towards zero keeps both sides of the net exact mirrors
local function idiv(a, b)
  if (a < 0) ~= (b < 0) then return -math.floor(-a / b) end
  return math.floor(a / b)
end

local function sign(v) return v > 0 and 1 or v < 0 and -1 or 0 end
local function clamp(v, lo, hi) return math.max(lo, math.min(hi, v)) end

local KIND = {}
for i = 1, 3 do
  local k = TUNE[i]
  KIND[i] = { speed = m(k.speed), last = k.last, lift = m(4 * k.peak), after = m(k.after),
              curve = m(k.curve), over = m(k.over) }
end
local HW, HL, SERVICE, NET = m(TUNE.half_width), m(TUNE.half_length), m(TUNE.service), m(TUNE.net)
local STEP = idiv(m(TUNE.speed), 60)
local DIAGONAL = idiv(STEP * 181, 256)
local REACH, HALF_REACH = m(TUNE.reach), idiv(m(TUNE.reach), 2)
local DEPTH = { { m(TUNE.short), m(TUNE.middle), m(TUNE.deep) } }
DEPTH[2], DEPTH[3] = DEPTH[1], { m(TUNE.lob_short), m(TUNE.lob_middle), m(TUNE.lob_deep) }

function sim.dir(who) return who == 1 and 1 or -1 end
function sim.side(s) return (s.pts[1] + s.pts[2]) % 2 == 0 and 1 or -1 end

-- the state ------------------------------------------------------------------------------------

local TOP = { "frame", "match", "phase", "timer", "server", "fault", "won", "game_won", "winner",
              "hitter", "kind", "serving", "bounces", "hits" }
local PAIRS = { "pts", "games", "total" }
local BALL = { "x", "y", "z", "x0", "y0", "z0", "x1", "y1", "x2", "y2", "n", "t", "lift" }
local PLAYER = { "x", "y", "prev", "shot", "age", "lock", "swing", "run", "again" }

local function zeros(names)
  local t = {}
  for _, k in ipairs(names) do t[k] = 0 end
  return t
end

function sim.hash(s)
  local h = 17
  local function add(v) h = (h * 31 + v % 2147483647) % 2147483647 end
  for _, k in ipairs(TOP) do add(s[k]) end
  for _, k in ipairs(PAIRS) do add(s[k][1]); add(s[k][2]) end
  for _, k in ipairs(BALL) do add(s.b[k]) end
  for who = 1, 2 do
    for _, k in ipairs(PLAYER) do add(s.p[who][k]) end
  end
  return h
end

local function enter(s, phase)
  s.phase, s.timer = phase, 0
  if phase ~= sim.PLAY then s.p[1].shot, s.p[2].shot = 0, 0 end
end

local function hold_ball(s, rise)
  local d, p = sim.dir(s.server), s.p[s.server]
  s.b.x, s.b.y, s.b.z = p.x + d * m(TUNE.hand_x), p.y, m(TUNE.hand_z) + rise
end

-- both back to their places, the server with the ball in his hand
local function start_point(s)
  local side = sim.side(s)
  for who = 1, 2 do
    local p, d = s.p[who], sim.dir(who)
    p.x = d * side * m(who == s.server and TUNE.serve_x or TUNE.receive_x)
    p.y = -d * m(TUNE.home)
    p.shot, p.age, p.lock, p.swing, p.run, p.again = 0, 0, 0, 0, 0, 0
  end
  s.b = zeros(BALL)
  s.hits, s.hitter, s.kind, s.serving, s.bounces = 0, 0, 0, 0, 0
  enter(s, sim.SERVE)
  hold_ball(s, 0)
end

local function start_match(s, server)
  s.match, s.server, s.fault, s.won, s.game_won, s.winner = s.match + 1, server, 0, 0, 0, 0
  s.pts, s.games = { 0, 0 }, { 0, 0 }
  start_point(s)
end

function sim.new()
  local s = zeros(TOP)
  s.total, s.p = { 0, 0 }, { zeros(PLAYER), zeros(PLAYER) }
  start_match(s, 1)
  return s
end

-- the score ------------------------------------------------------------------------------------

local function award(s, who)
  s.total[who], s.pts[who] = s.total[who] + 1, s.pts[who] + 1
  s.won, s.game_won, s.fault = who, 0, 0
  if s.pts[who] == 4 then           -- after 40-40 the next point decides
    s.pts, s.game_won = { 0, 0 }, 1
    s.games[who] = s.games[who] + 1
    s.server = 3 - s.server
    if s.games[who] == TUNE.games then s.winner = who end
  end
  enter(s, sim.POINT)
end

local function serve_fault(s)
  if s.fault == 1 then return award(s, 3 - s.server) end
  s.fault = 1
  enter(s, sim.FAULT)
end

-- out or in the net: the point (or the serve) is lost by who hit the ball
local function lose_ball(s)
  if s.serving == 1 then serve_fault(s) else award(s, 3 - s.hitter) end
end

-- the ball -------------------------------------------------------------------------------------

-- the lift of a path from height z0 that passes at `height`, `a` after its start and `c` before
-- its end: z(t) = z0 * (n - t) / n + lift * t * (n - t) / n^2
local function lift_over(z0, height, a, c)
  local dist = a + c
  return idiv(idiv((height - idiv(z0 * c, dist)) * dist, a) * dist, c)
end

-- the ball leaves the racket of `who` for the local target tx, ty, missed by ex, ey
local function launch(s, who, kind, tx, ty, ex, ey, curve)
  local d, b, k = sim.dir(who), s.b, KIND[kind]
  local x0, y0 = b.x * d, b.y * d
  if kind == 3 then ty, ey = ty + ey, 0 end -- a lob passes over the net player even when missed
  local dist = ty - y0
  local n = math.max(TUNE.shortest, idiv(dist * 60, k.speed))
  local lift = math.max(idiv(m(TUNE.half_gravity) * n * n, 3600), lift_over(b.z, k.over, -y0, ty))
  if kind == 3 and s.phase == sim.PLAY then
    local far = m(TUNE.lob_until)
    lift = math.max(lift, lift_over(b.z, k.over, far - y0, ty - far))
  end
  tx, ty = tx + ex, ty + ey
  b.x0, b.y0, b.z0, b.n, b.t, b.lift = b.x, b.y, b.z, n, 0, lift
  b.x1, b.y1 = tx * d, ty * d
  b.x2 = b.x1 + d * (idiv((tx - x0) * k.after, ty - y0) + curve * k.curve)
  b.y2 = b.y1 + d * k.after
  s.hitter, s.kind, s.bounces, s.hits = who, kind, 0, s.hits + 1
  s.p[who].shot, s.p[who].age, s.p[who].swing = 0, 0, TUNE.swing
end

-- one frame of the path, always computed from its start; true in the frame the ball lands
local function fly(b)
  if b.n == 0 then return false end
  local t, n = b.t + 1, b.n
  b.t = t
  b.x = b.x0 + idiv((b.x1 - b.x0) * t, n)
  b.y = b.y0 + idiv((b.y1 - b.y0) * t, n)
  b.z = idiv(b.z0 * (n - t), n) + idiv(b.lift * t * (n - t), n * n)
  return t == n
end

-- the path after the first bounce, or rest after the last one
local function bounce(s)
  local b, k = s.b, KIND[s.kind]
  b.x0, b.y0, b.z0, b.t = b.x1, b.y1, 0, 0
  if s.bounces == 0 then
    b.x1, b.y1, b.n, b.lift = b.x2, b.y2, k.last, k.lift
  else
    b.n, b.lift = 0, 0
  end
  s.bounces = s.bounces + 1
end

local function drop_at_net(s)
  local b = s.b
  b.x0, b.y0, b.z0, b.t, b.n, b.lift = b.x, b.y, b.z, 0, 24, 0
  b.x1, b.y1 = b.x, -sim.dir(s.hitter) * m(0.5)
  s.bounces = 1
end

local function landed_in(s)
  local d = sim.dir(s.hitter)
  local x, y = s.b.x * d, s.b.y * d
  if s.serving == 1 then
    x = -x * sim.side(s)            -- the box across: 0 is the middle line
    return x >= 0 and x <= HW and y > 0 and y <= SERVICE
  end
  return math.abs(x) <= HW and y > 0 and y <= HL
end

function sim.mark(s)
  if s.phase == sim.PLAY and s.bounces == 0 then return s.b.x1, s.b.y1 end
end

function sim.meet(s, who, y)
  local b, d = s.b, sim.dir(who)
  local xa, ya, xb, yb = b.x0, b.y0, b.x1, b.y1
  if s.bounces == 0 and y * d < b.y1 * d then xa, ya, xb, yb = b.x1, b.y1, b.x2, b.y2 end
  if ya == yb then return xa end
  return xa + idiv((xb - xa) * (y - ya), yb - ya)
end

-- the players ----------------------------------------------------------------------------------

local function held(bits, minus, plus)
  return (bit.band(bits, plus) ~= 0 and 1 or 0) - (bit.band(bits, minus) ~= 0 and 1 or 0)
end

-- the stroke whose button went down in this frame (0 = none)
local function pressed(p, bits)
  local new = bit.band(bits, bit.bnot(p.prev))
  p.prev = bits
  if bit.band(new, sim.A) ~= 0 then return 1 end
  if bit.band(new, sim.B) ~= 0 then return 2 end
  if bit.band(new, sim.X) ~= 0 then return 3 end
  return 0
end

local function walk(s, who, bits, stroke)
  local p, d = s.p[who], sim.dir(who)
  local dx, dy = held(bits, sim.LEFT, sim.RIGHT), held(bits, sim.DOWN, sim.UP)
  local serving = who == s.server and (s.phase == sim.SERVE or s.phase == sim.TOSS)
  if serving then dy = 0 end
  if s.phase == sim.OVER or serving and s.phase == sim.TOSS then dx, dy = 0, 0 end
  local step = dx ~= 0 and dy ~= 0 and DIAGONAL or STEP
  local x, y = p.x * d + dx * step, p.y * d + dy * step
  if serving then
    local side = sim.side(s)
    x = side * clamp(x * side, m(TUNE.serve_min), m(TUNE.serve_max))
  else
    x = clamp(x, -m(TUNE.wall_x), m(TUNE.wall_x))
    y = clamp(y, -m(TUNE.back), -m(TUNE.front))
  end
  -- with a stroke waiting for the ball the D-pad aims: it never takes him away from the ball to
  -- the side, and up and down only choose the depth (walking back he would outrun a slow ball)
  local aiming = p.shot > 0 or stroke > 0 and p.lock == 0 and s.phase == sim.PLAY
  if aiming and s.hitter ~= who then
    y = p.y * d
    local meet = sim.meet(s, who, p.y) * d
    if math.abs(x - meet) > math.abs(p.x * d - meet) then x = p.x * d end
  end
  p.run = (x ~= p.x * d or y ~= p.y * d) and p.run + 1 or 0
  p.x, p.y = x * d, y * d
end

local function whiff(p)
  p.shot, p.age, p.lock, p.swing = 0, 0, TUNE.whiff, TUNE.swing
end

local function ready_stroke(p, stroke)
  if p.shot > 0 then
    p.age = p.age + 1
    if p.age > TUNE.early then whiff(p) end
  elseif p.lock > 0 then
    p.lock = p.lock - 1
  elseif stroke > 0 then
    p.shot, p.age = stroke, 0
  end
end

local function hit(s, who, bits)
  local p, b, d = s.p[who], s.b, sim.dir(who)
  local dx = (b.x - p.x) * d
  if math.abs(dx) > REACH or b.z > m(TUNE.reach_high) or s.serving == 1 and s.bounces == 0 then
    return whiff(p)
  end
  local aim, off = held(bits, sim.LEFT, sim.RIGHT), math.max(0, math.abs(dx) - HALF_REACH)
  local ex, ey = sign(dx) * idiv(off * m(TUNE.miss_x), U), idiv(off * m(TUNE.miss_y), U)
  if b.z < m(TUNE.low_ball) then ey = -ey end
  s.serving = 0
  launch(s, who, p.shot, aim * m(TUNE.aim_x), DEPTH[p.shot][held(bits, sim.DOWN, sim.UP) + 2], ex, ey,
         aim == 0 and 1 or aim)
end

local function serve(s, kind, bits)
  local side, aim = sim.side(s), held(bits, sim.LEFT, sim.RIGHT)
  local late = math.abs(s.timer - TUNE.toss_top)
  if late > TUNE.toss_window then
    s.p[s.server].swing = TUNE.swing
    s.b.x0, s.b.y0, s.b.z0, s.b.x1, s.b.y1, s.b.n = s.b.x, s.b.y, s.b.z, s.b.x, s.b.y, 24
    s.bounces = 1                   -- the ball just falls
    return serve_fault(s)
  end
  local off = math.max(0, late - TUNE.toss_clean)
  s.serving = 1
  launch(s, s.server, kind, -side * m(TUNE.box_x) + aim * m(TUNE.box_aim), m(TUNE.box_y),
         -side * off * m(TUNE.off_x), off * m(TUNE.off_y), aim == 0 and 1 or aim)
  enter(s, sim.PLAY)
end

-- one frame ------------------------------------------------------------------------------------

local function play(s, bits, stroke, old_ball_y, old_y)
  ready_stroke(s.p[1], stroke[1])
  ready_stroke(s.p[2], stroke[2])
  local b, d = s.b, sim.dir(s.hitter)
  local landed = fly(b)
  if s.bounces == 0 and old_ball_y * d < 0 and b.y * d >= 0 and b.z < NET
     and math.abs(b.x) <= HW + m(TUNE.net_over) then
    drop_at_net(s)
    return lose_ball(s)
  end
  if landed then
    local good = s.bounces > 0 or landed_in(s)
    bounce(s)
    if not good then return lose_ball(s) end
    if s.bounces == 2 then return award(s, s.hitter) end
  end
  -- the ball crosses the line where the other player stands
  local who = 3 - s.hitter
  local p = s.p[who]
  if p.shot > 0 and (old_ball_y - old_y[who]) * d < 0 and (b.y - p.y) * d >= 0 then
    hit(s, who, bits[who])
  end
end

function sim.step(s, bits1, bits2)
  local bits, stroke, phase = { bits1, bits2 }, {}, s.phase
  local ball_y, old_y = s.b.y, { s.p[1].y, s.p[2].y }
  s.frame, s.timer = s.frame + 1, s.timer + 1
  for who = 1, 2 do
    local p = s.p[who]
    stroke[who] = pressed(p, bits[who])
    if p.swing > 0 then p.swing = p.swing - 1 end
    walk(s, who, bits[who], stroke[who])
  end
  if phase == sim.SERVE then
    hold_ball(s, 0)
    if stroke[s.server] > 0 then enter(s, sim.TOSS) end
  elseif phase == sim.TOSS then
    local top = TUNE.toss_top
    hold_ball(s, idiv(m(TUNE.toss) * s.timer * (2 * top - s.timer), top * top))
    if stroke[s.server] > 0 then serve(s, stroke[s.server], bits[s.server])
    elseif s.timer >= 2 * top then enter(s, sim.SERVE) end
  elseif phase == sim.PLAY then
    play(s, bits, stroke, ball_y, old_y)
  elseif phase == sim.OVER then
    for who = 1, 2 do
      if s.timer > TUNE.again_after and stroke[who] == 1 then s.p[who].again = 1 end
    end
    if s.p[1].again + s.p[2].again == 2 then start_match(s, 3 - s.winner) end
  else -- FAULT and POINT: the ball rolls on, then both go back to their places
    if fly(s.b) then bounce(s) end
    if s.timer >= (phase == sim.POINT and TUNE.points_pause or TUNE.fault_pause) then
      if s.winner > 0 then enter(s, sim.OVER) else start_point(s) end
    end
  end
end

return sim
