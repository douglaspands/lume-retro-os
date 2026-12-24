-- Lume Tennis: the match between two consoles, in lockstep over one byte stream (runs in plain
-- luajit: the clock and the transport come from outside).
--
-- Each console sends only its buttons, for the frame DELAY ahead, and simulates frame f once it
-- has both inputs of f; every HASH_EVERY frames each one sends a hash of the state and compares.
--
-- Public interface:
--   net.new(opts) -> match. opts:
--     role   "center" (player 1) or "member" (player 2)
--     name   of this console (8 letters and digits at most are kept; none = P1 or P2)
--     clock  function() -> seconds, any origin
--     open   function() -> transport or nil: the centre accepts, the member connects. Asked again
--            while nobody came, once a second by the member; never after the match started
--     stop   optional function(): called once when no other connection will be wanted
--     log    optional function(message)
--     version  optional, only for tests: the version told in the HELLO
--   transport: send(data) -> bytes taken, or nil when closed; receive() -> data ("" = nothing yet),
--     or nil when closed (after all the data was given); close()
--   match:update(dt, read, last_frame)  once per drawn frame: network, then the frames that are
--     due, up to last_frame (optional). read(state) -> bits held now (the D-pad, or all of them
--     from the bot), asked exactly once for each frame
--   match:poll()            only the network (update calls it)
--   match:press(bits)       a stroke button went down: kept until it goes in a frame
--   match:finish()          says BYE; frames that have both inputs still run
--   match.state   "waiting" "hello" "playing" "lost" "version" "ended" (the other said BYE and left)
--   match.bye     true once the other said BYE
--   match.game    the state of sim.lua   match.me  1 or 2   match.names  { player 1's, player 2's }
--   match.stats   hashes, desync, rtt, rtt_max, wait, stall_max, lost (seconds or nil), mark (the
--                 hash of frame MARK_FRAME or nil), started, stopped (clock times or nil)

local bit = require("bit")
local sim = require("sim")

local net = { PROTOCOL = 1, DELAY = 3, HASH_EVERY = 60, MARK_FRAME = 1200, SILENCE = 4, RETRY = 1,
              PING_EVERY = 1 }
-- the number in the HELLO changes with the protocol and with the rules
net.VERSION = net.PROTOCOL * 100 + sim.RULES

local STEP = 1 / 60
local Match = {}
Match.__index = Match

local function clean_name(name, player)
  name = (name or ""):gsub("%W", ""):sub(1, 8)
  return name ~= "" and name or "P" .. player
end

function net.new(o)
  local me = o.role == "center" and 1 or 2
  local n = setmetatable({ me = me, clock = o.clock, open = o.open, stop = o.stop or function() end,
    log = o.log or function() end, version = o.version or net.VERSION, state = "waiting", next_try = 0,
    names = { "P1", "P2" }, game = sim.new(), mine = {}, theirs = {}, send_next = net.DELAY, latch = 0,
    acc = 0, my_hash = {}, their_hash = {}, pings = {}, ping = 0, next_ping = 0, inbuf = "", outbuf = "",
    stats = { hashes = 0, desync = 0, rtt = 0, rtt_max = 0, wait = 0, stall_max = 0 } }, Match)
  n.names[me] = clean_name(o.name, me)
  return n
end

-- the connection -------------------------------------------------------------------------------

function Match:send(line) self.outbuf = self.outbuf .. line .. "\n" end

function Match:drop()
  if self.conn then self.conn:close() end
  self.conn = nil
end

-- the match cannot go on: nobody is looked for again
function Match:over(state, why)
  self:end_stall()
  self.log(state .. ": " .. why)
  self.state = state
  self.stats.stopped = self.clock()
  if state == "lost" then self.stats.lost = self.stats.stopped - self.last_data end
  if state ~= "version" then self:drop() end
  self.stop()
end

-- no use of this connection before the HELLO: another one is tried
function Match:again(why)
  self.log("no answer (" .. why .. "), waiting again")
  self:drop()
  self.state, self.inbuf, self.outbuf = "waiting", "", ""
  self.next_try = self.clock() + net.RETRY
end

function Match:connect()
  local now = self.clock()
  if now < self.next_try then return end
  if self.me == 2 then self.next_try = now + net.RETRY end
  self.conn = self.open()
  if not self.conn then return end
  self.state, self.last_data = "hello", self.clock()
  self:send("HELLO tennis " .. self.version .. " " .. self.names[self.me])
end

function Match:hello(rest)
  local game, version, name = rest:match("^(%S+) (%S+) ?(.*)$")
  if self.state ~= "hello" then return end
  if game ~= "tennis" or version ~= tostring(self.version) then
    return self:over("version", "the other console says " .. rest .. ", this one is " .. self.version)
  end
  self.names[3 - self.me] = clean_name(name, 3 - self.me)
  self.state, self.latch = "playing", 0
  self.stats.started = self.clock()
  self.log("match started as player " .. self.me)
end

function Match:line(line)
  local kind, rest = line:match("^(%u+) ?(.*)$")
  local a, b = (rest or ""):match("^(%d+) ?(%d*)$")
  a, b = tonumber(a), tonumber(b)
  if kind == "HELLO" then self:hello(rest)
  elseif kind == "BYE" then self.bye = true
  elseif kind == "I" and a and b then self.theirs[a] = b
  elseif kind == "H" and a and b then self.their_hash[a] = b
  elseif kind == "P" and a then self:send("Q " .. a)
  elseif kind == "Q" and self.pings[a] then
    local s = self.stats
    s.rtt = self.clock() - self.pings[a]
    s.rtt_max = math.max(s.rtt_max, s.rtt)
    self.pings[a] = nil
  else self.log("unknown line from the other console") end
end

function Match:flush()
  if not self.conn or self.outbuf == "" then return true end
  local sent = self.conn:send(self.outbuf)
  if sent then self.outbuf = self.outbuf:sub(sent + 1) end
  return sent ~= nil
end

function Match:poll()
  if self.state == "waiting" then self:connect() end
  if not self.conn then return end
  local now = self.clock()
  if self.state == "playing" and now >= self.next_ping then
    self.next_ping, self.ping = now + net.PING_EVERY, self.ping + 1
    self.pings[self.ping] = now
    self:send("P " .. self.ping)
  end
  local open = self:flush()
  while true do                     -- what already arrived is read even when the sending failed
    local data = self.conn:receive()
    if not data then open = false end
    if not data or data == "" then break end
    self.last_data = now
    self.inbuf = self.inbuf .. data
  end
  local lines, rest = self.inbuf:match("^(.*\n)([^\n]*)$")
  if lines then
    self.inbuf = rest
    for line in lines:gmatch("([^\n]*)\n") do self:line(line) end
  end
  self:compare()
  local silent = now - self.last_data >= net.SILENCE
  if self.state == "version" then   -- the other must get this HELLO too before the end
    if not open or silent or self.outbuf == "" then self:drop() end
  elseif not open or silent then
    local why = open and "silence" or "closed"
    if self.state == "hello" then self:again(why)
    elseif self.bye then self:over("ended", "the other console finished")
    else self:over("lost", why) end
  end
end

function Match:compare()
  for f, theirs in pairs(self.their_hash) do
    local mine = self.my_hash[f]
    if mine then
      self.stats.hashes = self.stats.hashes + 1
      if mine ~= theirs then
        self.stats.desync = self.stats.desync + 1
        self.log("desync at frame " .. f)
      end
      self.my_hash[f], self.their_hash[f] = nil, nil
    end
  end
end

-- the game -------------------------------------------------------------------------------------

function Match:press(bits)
  if self.state == "playing" then self.latch = bit.bor(self.latch, bits) end
end

function Match:end_stall()
  if not self.stalled then return end
  local s, t = self.stats, self.clock() - self.stalled
  s.wait, s.stall_max, self.stalled = s.wait + t, math.max(s.stall_max, t), nil
end

-- one frame of the game; false when the other console's buttons did not come yet
function Match:step(read)
  local g = self.game
  while self.state == "playing" and self.send_next <= g.frame + net.DELAY do
    local bits = bit.bor(read(g), self.latch)
    self.latch = 0
    self.mine[self.send_next] = bits
    self:send("I " .. self.send_next .. " " .. bits)
    self.send_next = self.send_next + 1
  end
  local f = g.frame
  local mine, theirs = self.mine[f], self.theirs[f]
  if f < net.DELAY then mine, theirs = 0, 0 end
  if not mine or not theirs then return false end
  self.mine[f], self.theirs[f] = nil, nil
  if self.me == 1 then sim.step(g, mine, theirs) else sim.step(g, theirs, mine) end
  if g.frame % net.HASH_EVERY == 0 then
    local h = sim.hash(g)
    self.my_hash[g.frame] = h
    if g.frame == net.MARK_FRAME then self.stats.mark = h end
    self:send("H " .. g.frame .. " " .. h)
  end
  return true
end

function Match:update(dt, read, last_frame)
  self:poll()
  if self.state ~= "playing" and self.state ~= "ended" then return end
  self.acc = math.min(self.acc + dt, 0.25)
  while self.acc >= STEP and self.game.frame < (last_frame or math.huge) do
    if not self:step(read) then
      if self.state == "playing" then self.stalled = self.stalled or self.clock() end
      self.acc = STEP               -- who runs ahead falls back, and no rush of frames afterwards
      break
    end
    self:end_stall()
    self.acc = self.acc - STEP
  end
  self:compare()
  self:flush()                      -- a closed connection is seen by the next poll
end

function Match:finish()
  if self.conn and self.state == "playing" then
    self:send("BYE")
    self:flush()
  end
end

return net
