-- Two matches of Lume Tennis joined in memory (openspec: lume-tennis, spec and design D1, D6, D7).
package.path = arg[0]:match("^(.*/)") .. "?.lua;" .. package.path
local h = require("harness")
local link = require("link")
local sim = require("sim")
local net = require("net")
local case, eq, ok = h.case, h.eq, h.ok

local function idle() return 0 end

-- buttons that depend only on the frame, as a person's do not depend on the state
local function script(seed)
  local next_bits, list = h.masher(seed), {}
  return function(state)
    local f = state.frame
    while #list <= f do list[#list + 1] = next_bits() end
    return list[f + 1]
  end
end

local function two(w, o1, o2)
  local a, b = w:console("center", o1), w:console("member", o2)
  return a, b, { a, b }
end

local function clean(a, b, least)
  for _, c in ipairs({ a, b }) do
    eq(c.match.stats.desync, 0, "differences")
    ok(c.match.stats.hashes >= least, "only " .. c.match.stats.hashes .. " checks, expected " .. least)
  end
end

-- the hash of a match in memory with this link, when both consoles get to `frame`
local function hash_at(frame, w, r1, r2, each)
  local hash = {}
  local a, b, all = two(w, { read = r1, last = frame }, { read = r2, last = frame })
  for _ = 1, 400 do
    w:run(0.5, all, each)
    if a.match.game.frame == frame and b.match.game.frame == frame then break end
  end
  for i, c in ipairs(all) do
    eq(c.match.game.frame, frame, "frame")
    hash[i] = sim.hash(c.match.game)
  end
  eq(hash[1], hash[2], "the two consoles")
  return hash[1], a, b
end

-- opening ---------------------------------------------------------------------------------------

case("the two consoles find each other and the centre serves", function()
  local w = link.new()
  local a, b, all = two(w, { read = idle, name = "R36S" }, { read = idle, name = "GA36" })
  w:run(3, all)
  for _, c in ipairs(all) do
    local m = c.match
    eq(m.state, "playing", "state"); eq(m.game.server, 1, "server")
    eq(m.names[1], "R36S", "name of player 1"); eq(m.names[2], "GA36", "name of player 2")
    ok(m.stats.started, "no start time")
  end
  eq(a.match.me, 1, "the centre"); eq(b.match.me, 2, "the member")
end)

case("names: 8 letters and digits, P1 and P2 when there is none", function()
  local w = link.new()
  local a, b, all = two(w, { read = idle }, { read = idle, name = "my-con sole!!" })
  w:run(1, all)
  for _, c in ipairs({ a, b }) do
    eq(c.match.names[1], "P1", "no name"); eq(c.match.names[2], "myconsol", "long name")
  end
end)

case("the centre alone waits, and the match starts by itself when the member comes", function()
  local w = link.new()
  local a = w:console("center", { read = idle })
  w:run(12, { a })
  eq(a.match.state, "waiting", "state"); eq(a.match.game.frame, 0, "frames")
  local b = w:console("member", { read = idle })
  w:run(2, { a, b })
  eq(a.match.state, "playing", "centre"); eq(b.match.state, "playing", "member")
end)

case("the member alone tries once a second until the centre listens", function()
  local w = link.new({ up = false })
  local b = w:console("member", { read = idle })
  w:run(10, { b })
  eq(b.match.state, "waiting", "state")
  ok(b.opens >= 8 and b.opens <= 11, b.opens .. " tries in 10 s")
  w.up = true
  local a = w:console("center", { read = idle })
  w:run(2, { a, b })
  eq(a.match.state, "playing", "centre"); eq(b.match.state, "playing", "member")
end)

case("a connection closed before the HELLO goes back to waiting, as through the proxy", function()
  local w = link.new({ up = false, proxy = true })
  local b = w:console("member", { read = idle })
  w:run(10, { b }, function() ok(b.match.state == "waiting" or b.match.state == "hello", b.match.state) end)
  ok(b.opens >= 4 and b.opens <= 11, b.opens .. " tries in 10 s")
  eq(b.stops, 0, "it gave up")
  w.up = true
  local a = w:console("center", { read = idle })
  w:run(3, { a, b })
  eq(a.match.state, "playing", "centre"); eq(b.match.state, "playing", "member")
end)

case("a half HELLO of a dead connection does not spoil the next one", function()
  for _, role in ipairs({ "center", "member" }) do
    local w = link.new()
    local n = 0
    local c
    c = w:console(role, { read = idle, open = function()
      n = n + 1
      local mine, theirs = w:pair()
      if n == 1 then theirs:send("HELLO ten"); theirs:close()
      else c.peer = theirs; theirs:send("HELLO tennis " .. net.VERSION .. " OTHER\n") end
      return mine
    end })
    w:run(4, { c })
    eq(c.match.state, "playing", role); eq(n, 2, "connections")
    local got = c.peer:receive()
    eq(got:match("^[^\n]*"), "HELLO tennis " .. net.VERSION .. " " .. c.match.names[c.match.me], "what the other gets first")
  end
end)

case("no answer to the HELLO for 4 seconds: waiting again, and another try", function()
  for _, role in ipairs({ "center", "member" }) do
    local w = link.new()
    local n = 0
    local c = w:console(role, { read = idle, open = function() n = n + 1; return (w:pair()) end })
    w:run(3.5, { c })
    eq(n, 1, "connections in 3.5 s"); eq(c.match.state, "hello", "state")
    local waited = false
    w:run(3, { c }, function() waited = waited or c.match.state == "waiting" end)
    ok(waited, "it did not go back to waiting"); eq(n, 2, "connections in 6.5 s"); eq(c.stops, 0, "it gave up")
  end
end)

-- the lockstep ----------------------------------------------------------------------------------

case("a good link: 60 frames a second whatever the panel, a check every second, no difference", function()
  for _, hz in ipairs({ 60, 55.69, 59.02 }) do
    local w = link.new({ hz = hz })
    local a, b, all = two(w)
    w:run(1, all)
    local f1, f2 = a.match.game.frame, b.match.game.frame
    w:run(20, all)
    ok(a.match.game.frame - f1 >= 59.4 * 20 and b.match.game.frame - f2 >= 59.4 * 20, "slow at " .. hz)
    ok(a.match.game.frame - f1 <= 60.6 * 20, "too fast at " .. hz)
    clean(a, b, 19)
  end
end)

case("each frame's buttons are asked once, in order", function()
  local w = link.new({ delay = 0.04 })
  local a, b, all = two(w)
  local asked = 0
  w:run(20, all)
  for _, c in ipairs(all) do
    asked = #c.asked
    ok(asked >= c.match.game.frame and asked <= c.match.game.frame + net.DELAY, asked .. " questions")
    for i = 2, asked do ok(c.asked[i] >= c.asked[i - 1], "out of order") end
  end
end)

case("a button works 3 frames later, on both consoles at the same frame", function()
  local w = link.new()
  local a, b, all = two(w, { read = function(s) return s.frame >= 100 and sim.RIGHT or 0 end }, { read = idle })
  local seen = {}
  w:run(4, all, function()
    for i, c in ipairs(all) do
      if not seen[i] and c.match.game.p[1].run > 0 then seen[i] = c.match.game.frame end
    end
  end)
  ok(seen[1] and seen[2], "the button did not arrive")
  eq(seen[1], 100 + 3 + 1, "frame after the first one with the button"); eq(seen[2], seen[1], "the other console")
end)

local MARK

case("two bots reach the mark of frame 1200", function()
  local w = link.new()
  local a, b, all = two(w)
  w:run(21, all)
  MARK = a.match.stats.mark
  ok(MARK, "no mark"); eq(b.match.stats.mark, MARK, "the member's mark")
  h.tell("mark", MARK)
  h.tell("mark_frame", net.MARK_FRAME)
end)

case("delay, held blocks, small pieces: the same state at the same frame", function()
  local r1, r2 = script(11), script(12)
  local good = hash_at(3000, link.new(), r1, r2)
  local rnd = h.random(5)
  for what, w in pairs({
    ["80 ms each way"] = link.new({ delay = 0.08 }),
    ["blocks held for 200 ms"] = link.new({ loss = function() return rnd(100) < 2 end }),
    ["pieces of 3 bytes, 5 taken at a time"] = link.new({ chunk = 3, take = 5 }),
    ["another panel"] = link.new({ hz = 55.7, delay = 0.03 }),
  }) do
    local hash, a, b = hash_at(3000, w, r1, r2)
    eq(hash, good, what)
    clean(a, b, 48)
  end
end)

case("the mark is the same with delay and with held blocks", function()
  local rnd = h.random(9)
  for _, w in ipairs({ link.new({ delay = 0.08 }), link.new({ loss = function() return rnd(100) < 2 end }) }) do
    local a, b, all = two(w)
    w:run(60, all)
    eq(a.match.stats.mark, MARK, "centre"); eq(b.match.stats.mark, MARK, "member")
    clean(a, b, 19)
    ok(a.match.stats.wait > 0 and a.match.stats.stall_max > 0, "the stops are not told")
  end
end)

case("the round trip is measured", function()
  local w = link.new({ delay = 0.1 })
  local a, b, all = two(w)
  w:run(10, all)
  for _, c in ipairs(all) do
    local s = c.match.stats
    ok(s.rtt >= 0.1999 and s.rtt < 0.26, "round trip " .. s.rtt); ok(s.rtt_max >= s.rtt, "the longest one")
  end
end)

case("a difference of state is counted and logged on both, and the match goes on", function()
  local w = link.new()
  local a, b, all = two(w, { read = idle }, { read = idle })
  w:run(3.5, all)
  clean(a, b, 2)
  b.match.game.p[2].x = b.match.game.p[2].x + 1
  w:run(3, all)
  for _, c in ipairs(all) do
    ok(c.match.stats.desync > 0, "not reported"); eq(c.match.state, "playing", "state")
    local logged = false
    for _, s in ipairs(c.logs) do logged = logged or s:find("desync") ~= nil end
    ok(logged, "not in the log")
    ok(c.match.game.frame > 360, "the match stopped")
  end
end)

case("each console compares every check it computed", function()
  local w = link.new()
  local a, b, all = two(w, { last = 1200 }, { last = 1200 })
  w:run(22, all)
  for _, c in ipairs(all) do eq(c.match.stats.hashes, 1200 / net.HASH_EVERY, "checks") end
  ok(net.HASH_EVERY <= 60, "less than one check a second")
end)

-- a link that stops -----------------------------------------------------------------------------

case("1 second of silence: both stop and go on from the same place", function()
  local r1, r2 = script(21), script(22)
  local good = hash_at(1800, link.new(), r1, r2)
  local w = link.new()
  local a, b, all = two(w, { read = r1, last = 1800 }, { read = r2, last = 1800 })
  w:run(10, all)
  local f1, f2 = a.match.game.frame, b.match.game.frame
  w.hold = true
  w:run(1, all)
  ok(a.match.game.frame - f1 <= net.DELAY + 1 and b.match.game.frame - f2 <= net.DELAY + 1, "it went on alone")
  eq(a.match.state, "playing", "centre"); eq(b.match.state, "playing", "member")
  w.hold = false
  w:run(0.1, all)
  ok(a.match.game.frame - f1 < 15, "a rush of frames after the stop")
  w:run(25, all)
  for _, c in ipairs(all) do
    eq(c.match.game.frame, 1800, "frames"); eq(sim.hash(c.match.game), good, "state")
    ok(c.match.stats.stall_max > 0.8 and c.match.stats.stall_max < 1.1, "longest stop " .. c.match.stats.stall_max)
    ok(c.match.stats.wait >= c.match.stats.stall_max, "time waited")
  end
  clean(a, b, 29)
end)

case("3.5 seconds of silence do not end the match", function()
  local w = link.new()
  local a, b, all = two(w)
  w:run(5, all)
  w.hold = true; w:run(3.5, all); w.hold = false
  local f = a.match.game.frame
  w:run(5, all)
  eq(a.match.state, "playing", "centre"); eq(b.match.state, "playing", "member")
  ok(a.match.game.frame > f + 200, "it did not go on")
  clean(a, b, 7)
end)

case("a match with nobody pressing anything is not taken as silent", function()
  local w = link.new()
  local a, b, all = two(w, { read = idle, last = 60 }, { read = idle, last = 60 })
  w:run(20, all)                                  -- no frame for 19 s: only the round trips
  eq(a.match.state, "playing", "centre"); eq(b.match.state, "playing", "member")
end)

local function stays_lost(w, all)
  local frames, opens = {}, {}
  for i, c in ipairs(all) do frames[i], opens[i] = c.match.game.frame, c.opens end
  w.hold = false
  w:run(20, all)
  for i, c in ipairs(all) do
    eq(c.match.state, "lost", "state later"); eq(c.match.game.frame, frames[i], "frames later")
    eq(c.opens, opens[i], "it looked for the other again"); eq(c.stops, 1, "calls of stop")
  end
end

case("the cable pulled: told within 5 seconds on both, and no way back to the match", function()
  local w = link.new()
  local a, b, all = two(w)
  w:run(6, all)
  w.hold = true
  local at, told = w.now, {}
  w:run(6, all, function()
    for i, c in ipairs(all) do
      if not told[i] and c.match.state == "lost" then told[i] = w.now - at end
    end
  end)
  for i, c in ipairs(all) do
    ok(told[i] and told[i] <= 5, "told after " .. tostring(told[i]))
    ok(told[i] >= 3.9, "too soon: " .. told[i])
    local s = c.match.stats
    ok(s.lost and s.lost >= 3.9 and s.lost <= 5, "lost time " .. tostring(s.lost)); ok(s.stopped, "no end time")
  end
  stays_lost(w, all)
end)

case("a connection closed after the HELLO is the end for both, at once", function()
  local w = link.new()
  local a, b, all = two(w)
  w:run(6, all)
  w:cut()
  w:run(0.1, all)
  eq(a.match.state, "lost", "centre"); eq(b.match.state, "lost", "member")
  clean(a, b, 5)
  stays_lost(w, all)
end)

case("the centre lost does not take another member", function()
  local w = link.new()
  local a, b, all = two(w)
  w:run(3, all)
  w:cut()
  w:run(1, all)
  local c = w:console("member", { read = idle })
  w:run(8, { a, c })
  eq(a.match.state, "lost", "centre"); ok(c.match.state ~= "playing", "the new member plays")
end)

-- versions --------------------------------------------------------------------------------------

case("other version: no match, and both say it, whoever is the older and with a slow link", function()
  for _, delay in ipairs({ 0, 0.15 }) do
    -- the last one: the centre still sends its HELLO when the member's is already here
    for _, take in ipairs({ { 4096, 4096 }, { 3, 3 }, { 4096, 1 } }) do
      for older = 1, 2 do
        local w = link.new({ delay = delay, take = take[1], centre_take = take[2] })
        local a, b, all = two(w, { version = older == 1 and net.VERSION - 1 or nil },
                              { version = older == 2 and net.VERSION - 1 or nil })
        w:run(8, all)
        for _, c in ipairs(all) do
          eq(c.match.state, "version", "state"); eq(c.match.game.frame, 0, "frames")
          eq(c.opens <= 12 and c.stops, 1, "calls of stop"); eq(c.match.stats.started, nil, "started")
        end
        for _, c in ipairs(w.conns) do ok(c[1].closed and c[2].closed, "a connection left open") end
        local opens = a.opens + b.opens
        w:run(5, all)
        eq(a.opens + b.opens, opens, "it tried again")
      end
    end
  end
end)

case("the version told has the rules in it", function()
  local rules = sim.RULES
  local function version(r)
    sim.RULES, package.loaded.net = r, nil
    return require("net").VERSION
  end
  local one, other = version(rules), version(rules + 1)
  sim.RULES, package.loaded.net = rules, net
  eq(one, net.VERSION, "the same rules"); ok(one ~= other, "other rules, the same version")
end)

-- buttons ---------------------------------------------------------------------------------------

case("a tap while the link is stopped counts, once, on both", function()
  local w = link.new()
  local a, b, all = two(w, { read = idle }, { read = idle })
  w:run(3, all)
  w.hold = true
  w:run(0.5, all)
  a.match:press(sim.A)
  w:run(0.5, all)
  eq(a.match.game.phase, sim.SERVE, "still stopped")
  w.hold = false
  w:run(0.3, all)
  eq(a.match.game.phase, sim.TOSS, "centre"); eq(b.match.game.phase, sim.TOSS, "member")
  w:run(3, all)                                    -- a second press would hit the ball
  eq(a.match.game.phase, sim.SERVE, "the toss fell"); eq(a.match.game.hits, 0, "strokes")
  clean(a, b, 5)
end)

case("two taps are two presses: the toss and the serve", function()
  local w = link.new({ delay = 0.02 })
  local a, b, all = two(w, { read = idle }, { read = idle })
  w:run(1, all)
  a.match:press(sim.A)
  w:run(0.6, all)
  eq(a.match.game.phase, sim.TOSS, "after the first tap")
  a.match:press(sim.A)
  w:run(0.2, all)
  for _, c in ipairs(all) do eq(c.match.game.phase, sim.PLAY, "after the second"); eq(c.match.game.hits, 1, "strokes") end
end)

case("a tap of the member reaches the centre", function()
  local w = link.new({ delay = 0.03 })
  local a, b, all = two(w, { read = idle }, { read = idle })
  w:run(1, all)
  local p1, p2 = a.match.game.p[2], b.match.game.p[2]
  local seen1, seen2
  b.match:press(sim.X)
  w:run(1, all, function() seen1 = seen1 or p1.prev == sim.X; seen2 = seen2 or p2.prev == sim.X end)
  ok(seen1 and seen2, "not seen: " .. tostring(seen1) .. " " .. tostring(seen2))
end)

case("taps before the match do not toss the first serve", function()
  local w = link.new({ delay = 0.1 })
  local a = w:console("center", { read = idle })
  a.match:press(sim.A)
  w:run(2, { a })
  a.match:press(sim.B)
  local b = w:console("member", { read = idle })
  local pressed = 0
  w:run(4, { a, b }, function()
    if a.match.state ~= "playing" then a.match:press(sim.A); pressed = pressed + 1 end
    if a.match.state == "hello" then pressed = pressed + 1000 end
    eq(a.match.game.phase, sim.SERVE, "phase")
  end)
  ok(pressed > 1000, "no tap was made in the hello state")
  ok(a.match.game.frame > 100, "no match")
end)

-- the end ---------------------------------------------------------------------------------------

case("playing again on the same connection: whole matches, one after the other", function()
  local w = link.new({ delay = 0.02 })
  local a, b, all = two(w)
  local winner, server, frame
  for _ = 1, 900 do
    w:run(1, all)
    local g = a.match.game
    if g.winner ~= 0 and not winner then winner, frame = g.winner, g.frame end
    if winner and g.match > 1 and not server then server = g.server end
    if g.match >= 3 then break end
  end
  ok(winner, "no match came to an end")
  eq(server, 3 - winner, "server of the second match")
  ok(a.match.game.match >= 3, "no third match")
  ok(a.match.game.frame > frame, "the frames went back")
  eq(#w.conns, 1, "connections"); eq(a.match.state, "playing", "state")
  clean(a, b, math.floor(a.match.game.frame / 60) - 1)
  h.tell("match_frames", frame)
end)

case("only one wants to play again: both know who is waiting", function()
  local w = link.new()
  local a, b, all = two(w, { read = idle }, { read = idle })
  w:run(1, all)
  for _, c in ipairs(all) do c.match.game.phase, c.match.game.timer, c.match.game.winner = sim.OVER, 0, 2 end
  w:run(1.5, all)
  a.match:press(sim.A)
  w:run(1, all)
  for _, c in ipairs(all) do
    eq(c.match.game.phase, sim.OVER, "phase"); eq(c.match.game.p[1].again, 1, "accepted")
    eq(c.match.game.p[2].again, 0, "not accepted")
  end
  b.match:press(sim.A)
  w:run(1, all)
  for _, c in ipairs(all) do eq(c.match.game.phase, sim.SERVE, "phase"); eq(c.match.game.server, 1, "the loser serves") end
end)

case("the end of the test: both get to the last frame and to the same score, the later one too", function()
  local w = link.new({ delay = 0.05 })
  local a, b, all = two(w, { last = 1500 }, { last = 1500 })
  local said = {}
  w:run(60, all, function()
    for i, c in ipairs(all) do
      if c.match.game.frame == 1500 and not said[i] then c.match:finish(); said[i] = w.now end
      if said[i] and (c.match.bye or w.now - said[i] > 2) then c.match:drop() end
    end
  end)
  for _, c in ipairs(all) do
    eq(c.match.game.frame, 1500, "frames"); ok(c.match.state == "playing" or c.match.state == "ended", c.match.state)
    ok(c.match.bye, "no BYE")
  end
  eq(sim.hash(a.match.game), sim.hash(b.match.game), "state")
  clean(a, b, 24)
end)

case("the other one leaving the game is the end, and not a lost link", function()
  local w = link.new()
  local a, b, all = two(w)
  w:run(3, all)
  a.match:finish(); a.match:drop()
  w:run(1, { b })
  eq(b.match.state, "ended", "state"); eq(b.stops, 1, "calls of stop")
  local opens = b.opens
  w:run(5, { b })
  eq(b.opens, opens, "it looked for the other again")
end)

-- the bot over the link -------------------------------------------------------------------------

case("in 60 seconds both bots score, as the device test asks", function()
  local w = link.new()
  local a, b, all = two(w, { last = 3600 }, { last = 3600 })
  local both
  w:run(62, all, function()
    local t = a.match.game.total
    if t[1] > 0 and t[2] > 0 and not both then both = a.match.game.frame end
  end)
  ok(both, "one of them did not score")
  h.tell("both_scored", both)
end)
