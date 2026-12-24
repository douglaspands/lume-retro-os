-- Lume Tennis: two consoles, one player on each. This file joins the parts: the match lume-run
-- tells (docs/LUME-LINK.md, "Partida de jogos LÖVE"), the gamepad, the sockets, the result file.
--
-- The match comes from the environment: LUME_LINK_ROLE, LUME_LINK_SERVER, LUME_LINK_NAME; or, for
-- the device test, from CONF_FILE (key=value lines: role, server, name, auto, seconds), which a
-- real match ignores: a file left by a test that died must not play for the user. auto=1
-- plays by itself (also TENNIS_AUTO), seconds=N quits after N seconds of play (TENNIS_SECONDS).
-- The result goes to RESULT_FILE every second, key=value on one line.

local bit = require("bit")
local socket = require("socket")
local sim = require("sim")
local bot = require("bot")
local net = require("net")
local view = require("view")

local CONF_FILE = "/tmp/lume-test-link.conf"
local RESULT_FILE = "/tmp/lume-test-tennis.result"
local LINGER = 2                    -- seconds the last frame waits for the other console's end

local cfg = {}
local match                         -- nil: opened without a match
local server
local show = false
local shown, write_at = 0, 0
local finished_at, done
local next_bind = 0

local function log(msg) io.stderr:write("tennis: " .. msg .. "\n") end

local function read_config()
  cfg = { role = os.getenv("LUME_LINK_ROLE"), server = os.getenv("LUME_LINK_SERVER"),
          name = os.getenv("LUME_LINK_NAME"), auto = os.getenv("TENNIS_AUTO"),
          seconds = os.getenv("TENNIS_SECONDS") }
  local f = not cfg.role and io.open(CONF_FILE, "r")
  if f then
    for line in f:lines() do
      local k, v = line:match("^%s*([%w_]+)%s*=%s*(.-)%s*$")
      if k then cfg[k] = v end
    end
    f:close()
  end
  cfg.auto, cfg.seconds = cfg.auto == "1", tonumber(cfg.seconds)
  cfg.host, cfg.port = (cfg.server or ""):match("^([%d%.]+):(%d+)$")
  if cfg.role ~= "center" and cfg.role ~= "member" then cfg.role = nil end
  if cfg.role and not cfg.host then
    log("bad server address: no match")
    cfg.role = nil
  end
end

-- the transport of net.lua over LuaSocket ------------------------------------------------------

local function transport(conn)
  conn:settimeout(0)
  conn:setoption("tcp-nodelay", true)
  return {
    send = function(_, data)
      local last, err, partial = conn:send(data)
      if err == "closed" then return nil end
      return last or partial or 0
    end,
    receive = function()
      local data, err, partial = conn:receive(8192)
      data = data or partial or ""
      if data == "" and err == "closed" then return nil end
      return data
    end,
    close = function() conn:close() end,
  }
end

local function accept()
  if not server then
    local now, err = love.timer.getTime()
    if now < next_bind then return nil end
    next_bind = now + net.RETRY
    -- only on the address of the match: never on another network of the console
    server, err = socket.bind(cfg.host, tonumber(cfg.port))
    if not server then log("bind failed: " .. tostring(err)); return nil end
    server:settimeout(0)
    log("listening on port " .. cfg.port)
  end
  local conn = server:accept()
  return conn and transport(conn)
end

local function connect()
  local conn = socket.tcp()
  conn:settimeout(0.2)
  if conn:connect(cfg.host, tonumber(cfg.port)) then return transport(conn) end
  conn:close()
end

local function stop_listening()
  if server then server:close() end
  server = nil
end

-- the buttons ----------------------------------------------------------------------------------

local DPAD = { dpleft = sim.LEFT, dpright = sim.RIGHT, dpup = sim.UP, dpdown = sim.DOWN }
local KEYS = { left = sim.LEFT, right = sim.RIGHT, up = sim.UP, down = sim.DOWN }
local STROKES = { a = sim.A, b = sim.B, x = sim.X }

local function read_buttons(state)
  if cfg.auto then return bot.buttons(state, match.me) end
  local bits = 0
  for key, b in pairs(KEYS) do
    if love.keyboard.isDown(key) then bits = bit.bor(bits, b) end
  end
  -- every gamepad: the first joystick of a console is the raw device, which says nothing
  for _, pad in ipairs(love.joystick.getJoysticks()) do
    if pad:isGamepad() then
      for button, b in pairs(DPAD) do
        if pad:isGamepadDown(button) then bits = bit.bor(bits, b) end
      end
    end
  end
  return bits
end

local function press(button)
  if button == "back" then show = not show
  elseif STROKES[button] and match and not cfg.auto then match:press(STROKES[button]) end
end

function love.gamepadpressed(_, button) press(button) end

function love.keypressed(key) press(key == "tab" and "back" or key) end

-- the result -----------------------------------------------------------------------------------

local function write_result()
  local f = io.open(RESULT_FILE, "w")
  if not f then return end
  if not match then
    f:write("role=alone peer=alone frames=0 done=0\n")
    return f:close()
  end
  local s, g = match.stats, match.game
  local played = s.started and (finished_at or s.stopped or love.timer.getTime()) - s.started or 0
  local function ms(seconds) return math.floor(seconds * 1000 + 0.5) end
  -- where each player is, in cm to his own right of the middle: the buttons seen by the invite test
  local function across(who) return math.floor(g.p[who].x * sim.dir(who) * 100 / sim.U + 0.5) end
  f:write(string.format("role=%s peer=%s frames=%d played_s=%.2f fps=%.1f wait_ms=%d hashes=%d desync=%d "
    .. "score=%d:%d games=%d:%d rtt_ms=%d rtt_max_ms=%d stall_max_ms=%d lost_ms=%d mark=%s across=%d:%d up=%d done=%d\n",
    cfg.role, match.state, g.frame, played, played > 0 and shown / played or 0, ms(s.wait), s.hashes, s.desync,
    g.total[1], g.total[2], g.games[1], g.games[2], ms(s.rtt), ms(s.rtt_max), ms(s.stall_max), ms(s.lost or 0),
    s.mark or "-", across(1), across(2), math.floor(love.timer.getTime()), done and 1 or 0))
  f:close()
end

local function finish()
  done = true
  if match then
    match:finish()
    match:drop()
  end
  stop_listening()
  write_result()
end

-- LÖVE -----------------------------------------------------------------------------------------

function love.load()
  read_config()
  view.language(os.getenv("LANG"))
  if not cfg.role then return end
  match = net.new({ role = cfg.role, name = cfg.name, clock = love.timer.getTime, log = log,
                    open = cfg.role == "center" and accept or connect, stop = stop_listening })
  log("match as " .. cfg.role .. " with " .. cfg.server)
end

function love.update(dt)
  local now = love.timer.getTime()
  if match then
    local last = cfg.seconds and cfg.seconds * 60
    match:update(dt, read_buttons, last)
    if last and match.game.frame >= last then
      if not finished_at then
        finished_at = now
        match:finish()
      end
      -- the other console may still be some frames behind: its last hashes and its BYE
      if match.bye or not match.conn or now - finished_at > LINGER then
        finish()
        love.event.quit()
        return
      end
    end
  end
  if now >= write_at then
    write_at = now + 1
    write_result()
  end
end

function love.draw()
  if match and match.state == "playing" and not finished_at then shown = shown + 1 end
  view.draw({ me = match and match.me or 1, state = match and match.state or "alone", show = show,
              game = match and match.game, names = match and match.names, stats = match and match.stats })
end

function love.quit()
  if not done then finish() end
  return false
end
