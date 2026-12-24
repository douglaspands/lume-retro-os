-- main.lua of Lume Tennis as a member, on a LÖVE, a socket and a file system made here, against
-- another match in memory: the line of the result that the device tests read, and the buttons.
-- The real LÖVE, socket and gamepad are proved only on the consoles.
package.path = arg[0]:match("^(.*/)") .. "?.lua;" .. package.path
local h = require("harness")
local link = require("link")
local sim = require("sim")
local view = require("view")
local case, eq, ok = h.case, h.eq, h.ok

local RESULT = "/tmp/lume-test-tennis.result"

local function game(conf, vars)
  local w = link.new()
  local g = { w = w, result = "", quit = false, sockets = 0, down = {}, ui = nil }
  local pad = { isGamepad = function() return true end, isGamepadDown = function(_, b) return g.down[b] or false end }
  local raw = { isGamepad = function() return false end, isGamepadDown = function() error("the raw device") end }
  love = { timer = { getTime = function() return w.now end }, keyboard = { isDown = function() return false end },
           joystick = { getJoysticks = function() return { raw, pad } end },
           event = { quit = function() g.quit = true end } }
  package.loaded.socket = { bind = function() error("a member does not listen") end, tcp = function()
    g.sockets = g.sockets + 1
    local mine
    return {
      settimeout = function() end, setoption = function() end,
      connect = function(_, host, port)
        g.address = host .. ":" .. port
        local theirs
        mine, theirs = w:pair()
        w.waiting[#w.waiting + 1] = theirs
        return 1
      end,
      send = function(_, data)
        local n = mine:send(data)
        if n then return n end
        return nil, "closed", 0
      end,
      receive = function()
        local data = mine:receive()
        if data then return nil, "timeout", data end
        return nil, "closed", ""
      end,
      close = function() if mine then mine:close() end end,
    }
  end }
  local files = setmetatable({ open = function(path, mode)
    if path == RESULT and mode == "w" then
      return { write = function(_, s) g.result = s end, close = function() end }
    end
    if path == "/tmp/lume-test-link.conf" and conf then
      return { lines = function() return conf:gmatch("[^\n]+") end, close = function() end }
    end
  end, stderr = { write = function() end } }, { __index = io })
  local env = setmetatable({ io = files, os = { getenv = function(k) return vars and vars[k] end } }, { __index = _G })
  view.draw = function(ui) g.ui = ui end
  setfenv(assert(loadfile(arg[1] .. "/main.lua")), env)()
  love.load()
  g.tick = function()
    if not g.quit then love.update(1 / 60); love.draw() end
  end
  return g, w
end

case("opened without a match: it says so and looks for nobody", function()
  local g, w = game(nil)
  w:run(3, { g })
  eq(g.ui.state, "alone", "state"); eq(g.sockets, 0, "sockets")
  ok(g.result:find("peer=alone"), g.result)
end)

case("a real match ignores the file a dead test left", function()
  local g, w = game("role=center\nserver=9.9.9.9:1\nauto=1\nseconds=1\n",
                    { LUME_LINK_ROLE = "member", LUME_LINK_SERVER = "10.0.0.1:55435", LUME_LINK_NAME = "GA36" })
  local c = w:console("center", { read = function() return 0 end })
  w:run(5, { g, c })
  eq(g.address, "10.0.0.1:55435", "address"); ok(not g.quit, "it quit")
  eq(g.ui.game.phase, sim.SERVE, "somebody played")
end)

case("the automatic match writes the line the device test reads", function()
  local g, w = game("role=member\nserver=10.0.0.1:55435\nauto=1\nseconds=60\nname=GA36\n")
  local c = w:console("center", { name = "R36S", last = 3600 })
  local said
  w:run(70, { g, c }, function()
    if c.match.game.frame == 3600 and not said then c.match:finish(); said = true end
  end)
  eq(g.address, "10.0.0.1:55435", "address"); ok(g.quit, "it did not quit at the end")
  h.tell("result", g.result:gsub("%s+$", ""))
end)

case("the link cut: the line says lost, and the game stays open", function()
  local g, w = game("role=member\nserver=10.0.0.1:55435\nauto=1\nseconds=600\n")
  local c = w:console("center", {})
  w:run(20, { g, c })
  w:cut()
  w:run(5, { g, c })
  ok(not g.quit, "it quit"); eq(g.ui.state, "lost", "state")
  h.tell("cut", g.result:gsub("%s+$", ""))
end)

case("the D-pad of the gamepad moves the player, and the line shows it", function()
  local g, w = game("role=member\nserver=10.0.0.1:55435\n")
  local c = w:console("center", { read = function(s) return s.frame < 30 and sim.RIGHT or 0 end })
  w:run(1.5, { g, c })
  h.tell("moved_one", g.result:gsub("%s+$", ""))
  g.down.dpright = true
  w:run(0.5, { g, c })
  g.down.dpright = nil
  w:run(2, { g, c })
  h.tell("moved_both", g.result:gsub("%s+$", ""))
end)

case("A, B and X are strokes, Select only shows the line of measures", function()
  for _, button in ipairs({ "a", "b", "x", "y", "back" }) do
    local g, w = game("role=member\nserver=10.0.0.1:55435\n")
    local c = w:console("center", { read = function() return 0 end })
    w:run(1, { g, c })
    eq(g.ui.show, false, "the line at first")
    local prev = 0
    love.gamepadpressed(nil, button)
    w:run(0.5, { g, c }, function() prev = math.max(prev, c.match.game.p[2].prev) end)
    eq(prev, ({ a = sim.A, b = sim.B, x = sim.X, y = 0, back = 0 })[button], "the button " .. button .. " on the other console")
    eq(g.ui.show, button == "back", "the line of measures")
    if button == "back" then
      local f = g.ui.game.frame
      w:run(1, { g, c })
      ok(g.ui.game.frame >= f + 59, "Select stopped the match")
      love.gamepadpressed(nil, "back")
      g.tick()
      eq(g.ui.show, false, "the second Select")
    end
  end
end)
