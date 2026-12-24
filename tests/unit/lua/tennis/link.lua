-- Two consoles of Lume Tennis on one PC: a clock that only the test moves and a byte stream in
-- memory, with the faults of a real link. Nothing here knows the protocol.
--
--   local w = link.new({ delay = seconds each way, chunk = most bytes given by one receive,
--                        take = most bytes taken by one send (centre_take: only of the centre), loss = function() -> true to hold a block })
--   w.hold = true       the link goes silent: nothing arrives, nothing is lost (false: all of it comes)
--   w.up = false        the centre does not listen (the member finds nobody)
--   w.proxy = true      as the proxy of the PC: with the centre not listening the member is taken
--                       and dropped at once
--   w:console(role, opts) -> { match, opens, stops, logs, asked, tick() }
--   w:run(seconds, consoles, each)   draws at w.hz pictures a second; each(w) before every one
local net = require("net")
local bot = require("bot")

local link = {}
local World = {}
World.__index = World

local LOSS_PAUSE = 0.2

function link.new(o)
  local w = setmetatable({ now = 100, delay = 0, hz = 60, up = true, conns = {}, waiting = {} }, World)
  for k, v in pairs(o or {}) do w[k] = v end
  return w
end

-- one end of a connection; a.other is the other one
local function make_end(w)
  local e = { w = w, queue = {}, closed = false }
  local function gone() return e.other.closed and not w.hold and w.now >= e.other.closed_at + w.delay end
  function e:send(data)
    if self.closed or gone() then return nil end
    local take = self.centre and w.centre_take or w.take
    if take then data = data:sub(1, take) end
    if #data > 0 then
      local at = w.now + w.delay + (w.loss and w.loss() and LOSS_PAUSE or 0)
      at = math.max(at, self.last or 0)            -- a stream keeps its order
      self.last = at
      local q = self.other.queue
      q[#q + 1] = { at = at, data = data }
    end
    return #data
  end
  function e:receive()
    if self.closed then return nil end
    if w.hold then return "" end
    local first = self.queue[1]
    if not first and gone() then return nil end
    if not first then return "" end
    if first.at > w.now then return "" end
    local data = first.data
    if w.chunk and #data > w.chunk then
      first.data = data:sub(w.chunk + 1)
      return data:sub(1, w.chunk)
    end
    table.remove(self.queue, 1)
    return data
  end
  function e:close() if not self.closed then self.closed, self.closed_at = true, w.now end end
  return e
end

function World:pair()
  local a, b = make_end(self), make_end(self)
  a.other, b.other, b.centre = b, a, true       -- the member connects, the centre accepts
  self.conns[#self.conns + 1] = { a, b }
  return a, b
end

function World:cut()                               -- a reset, seen by both at once
  for _, c in ipairs(self.conns) do c[1]:close(); c[2]:close() end
end

function World:console(role, o)
  o = o or {}
  local c = { opens = 0, stops = 0, logs = {}, asked = {} }
  local function open()
    c.opens = c.opens + 1
    if o.open then return o.open() end
    if role == "center" then return table.remove(self.waiting, 1) end
    if self.up then
      local mine, theirs = self:pair()
      self.waiting[#self.waiting + 1] = theirs
      return mine
    elseif self.proxy then
      local mine, theirs = self:pair()
      theirs:close()
      return mine
    end
  end
  c.match = net.new({ role = role, name = o.name, version = o.version, open = open,
    clock = function() return self.now end, stop = function() c.stops = c.stops + 1 end,
    log = function(s) c.logs[#c.logs + 1] = s end })
  local read = o.read or bot.buttons
  function c.tick()
    local m = c.match
    m:update(1 / self.hz, function(state)
      c.asked[#c.asked + 1] = state.frame
      return read(state, m.me)
    end, o.last)
  end
  return c
end

function World:run(seconds, consoles, each)
  for _ = 1, math.floor(seconds * self.hz + 0.5) do
    self.now = self.now + 1 / self.hz
    if each then each(self) end
    for _, c in ipairs(consoles) do c.tick() end
  end
end

return link
