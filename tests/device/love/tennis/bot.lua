-- Lume Tennis: the automatic player of the test. It decides from the state of the game alone, so
-- the same match comes out on both consoles and whatever the delay of the link.
--
-- Public interface:
--   bot.buttons(state, who) -> the bits player `who` (1 or 2) holds, from sim.lua's buttons
-- Ask once for each frame. In a match its buttons are used 3 frames after the state they came from
-- (net.DELAY); played directly on the state they work too, but it is another match.
--
-- It loses points on purpose, at moments fixed by the score: each point has a number of strokes
-- after which the player who should answer lets the ball go, and some serves are faults.

local sim = require("sim")
local bot = {}

local U = sim.U
local LAG = 3                       -- net.DELAY
local CLOSE = math.floor(0.12 * U)  -- near enough to a place

local function seed(s) return s.total[1] * 5 + s.total[2] * 3 + s.match * 7 end

-- the D-pad towards a local place
local function go(s, who, x, y)
  local d, p, bits = sim.dir(who), s.p[who], 0
  local dx, dy = x - p.x * d, y - p.y * d
  if dx < -CLOSE then bits = sim.LEFT elseif dx > CLOSE then bits = sim.RIGHT end
  if dy < -CLOSE then bits = bits + sim.DOWN elseif dy > CLOSE then bits = bits + sim.UP end
  return bits
end

local function stroke(s)
  local n = (seed(s) + s.hits * 5) % 7
  return n < 4 and sim.A or n < 6 and sim.B or sim.X
end

local function aim(s)
  local n = (seed(s) * 2 + s.hits * 4) % 9
  local across, along = n % 3, math.floor(n / 3)
  return (across == 1 and sim.LEFT or across == 2 and sim.RIGHT or 0)
         + (along == 1 and sim.UP or along == 2 and sim.DOWN or 0)
end

local function serve(s)
  if s.phase == sim.SERVE then return s.timer >= 40 and s.timer % 20 < 2 and sim.A or 0 end
  local n = seed(s) % 11
  local wrong = n == 5 or n == 8 and s.fault == 0     -- a double fault, a first fault
  local at = sim.TUNE.toss_top - LAG - (wrong and 18 or 0)
  local bits = seed(s) % 2 == 0 and sim.LEFT or sim.RIGHT
  if s.timer >= at and s.timer < at + 2 then bits = bits + stroke(s) end
  return bits
end

local function answer(s, who)
  if s.hits >= 3 + seed(s) % 8 then return 0 end      -- lets this one go
  local d, p, b, home = sim.dir(who), s.p[who], s.b, math.floor(sim.TUNE.home * U)
  local first, last = -b.y1 * d, -b.y2 * d            -- metres behind the net, of the two bounces
  if s.bounces == 1 then first, last = -b.y0 * d, -b.y1 * d end
  local stand = math.max(first + math.floor(1.2 * U), math.min(home, first + math.floor((last - first) * 0.35)))
  if s.bounces == 1 and math.abs(b.y - p.y) < 2.8 * U then
    return aim(s) + (p.shot == 0 and p.lock == 0 and stroke(s) or 0)
  end
  return go(s, who, sim.meet(s, who, -stand * d) * d, -stand)
end

function bot.buttons(s, who)
  if s.phase == sim.OVER then       -- each one accepts another match at his own moment
    return s.timer >= 60 + who * 40 and s.timer % 20 < 2 and sim.A or 0
  end
  if s.phase == sim.SERVE or s.phase == sim.TOSS then
    return s.server == who and serve(s) or 0
  end
  if s.phase ~= sim.PLAY then return 0 end
  if s.hitter ~= who then return answer(s, who) end
  return go(s, who, 0, -math.floor(sim.TUNE.home * U))
end

return bot
