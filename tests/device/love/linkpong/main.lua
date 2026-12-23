-- Link Pong: the test game of a LÖVE match between two consoles (lume-link 13).
--
-- Lockstep over one TCP connection: each console sends only its buttons, for the logic frame
-- DELAY frames ahead, and simulates frame f once it has both inputs of f. The game runs in
-- integers, so both consoles compute the same state; every HASH_EVERY frames each one sends
-- a hash of it and the other compares, a different hash is a desync.
--
-- The match comes from the environment (the contract lume-run will give a LÖVE game):
--   LUME_LINK_ROLE=center|member   LUME_LINK_SERVER=<ip>:<port>
-- or, for the device test, from /tmp/lume-test-linkpong.conf (key=value lines: role, server,
-- auto, seconds). auto=1 plays by itself; seconds=N quits after N seconds of play. Without a
-- match the game is one player against the console.
--
-- The result goes to /tmp/lume-test-linkpong.result every second (key=value on one line).

local socket = require("socket")

local CONF_FILE = "/tmp/lume-test-linkpong.conf"
local RESULT_FILE = "/tmp/lume-test-linkpong.result"
local PROTOCOL = "HELLO linkpong 1"
local DELAY = 3
local STEP = 1 / 60
local HASH_EVERY = 60

-- the field, in units of 1/256 pixel
local S = 256
local W, H = 640, 480
local PW, PH, BALL = 10, 64, 8
local LX, RX = 20, 610
local PADDLE_SPEED = 6

local cfg = { role = nil, host = nil, port = nil, auto = false, seconds = nil }
local net = { server = nil, conn = nil, inbuf = "", outbuf = "", hello_in = false,
              hello_out = false, state = "alone", next_try = 0, bye = false }
local game = {}
local inputs = { mine = {}, theirs = {}, send_next = DELAY }
local stats = { frames = 0, shown = 0, wait = 0, hashes = 0, desync = 0, mine = {}, theirs = {},
                fps = 0, fps_frames = 0, fps_time = 0, write_at = 0, done = false, start = nil }
local acc = 0

local function log(msg)
  io.stderr:write("linkpong: " .. msg .. "\n")
end

local function read_config()
  local role = os.getenv("LUME_LINK_ROLE")
  local server = os.getenv("LUME_LINK_SERVER")
  local auto = os.getenv("LINKPONG_AUTO")
  local seconds = os.getenv("LINKPONG_SECONDS")
  local f = io.open(CONF_FILE, "r")
  if f then
    for line in f:lines() do
      local k, v = line:match("^%s*([%w_]+)%s*=%s*(.-)%s*$")
      if k == "role" then role = v
      elseif k == "server" then server = v
      elseif k == "auto" then auto = v
      elseif k == "seconds" then seconds = v end
    end
    f:close()
  end
  cfg.auto = auto == "1"
  cfg.seconds = tonumber(seconds)
  if role == "center" or role == "member" then
    local host, port = (server or ""):match("^([%d%.]+):(%d+)$")
    if host then
      cfg.role, cfg.host, cfg.port = role, host, tonumber(port)
    else
      log("bad server address, playing alone")
    end
  end
end

-- the game -------------------------------------------------------------------------------------

-- LuaJIT (Lua 5.1) has no // operator; every value of the game stays an integer below 2^53
local function idiv(a, b)
  return math.floor(a / b)
end

local HALF_BALL, HALF_PADDLE = idiv(BALL * S, 2), idiv(PH * S, 2)

local function serve(dir)
  game.bx, game.by = idiv(W, 2) * S, idiv(H, 2) * S
  game.vx = dir * 4 * S
  game.vy = ((game.frame * 37) % 7 - 3) * idiv(S, 2)
end

local function new_game()
  local mid = idiv(H - PH, 2) * S
  game = { frame = 0, ly = mid, ry = mid, sl = 0, sr = 0 }
  serve(1)
end

local function move(y, bits)
  if bits % 2 == 1 then y = y - PADDLE_SPEED * S end
  if bits >= 2 then y = y + PADDLE_SPEED * S end
  if y < 0 then y = 0 end
  if y > (H - PH) * S then y = (H - PH) * S end
  return y
end

local function bounce(py)
  return idiv((game.by + HALF_BALL) - (py + HALF_PADDLE), 8)
end

local function simulate(left, right)
  game.ly = move(game.ly, left)
  game.ry = move(game.ry, right)
  game.bx = game.bx + game.vx
  game.by = game.by + game.vy
  if game.by < 0 then game.by, game.vy = -game.by, -game.vy end
  local bottom = (H - BALL) * S
  if game.by > bottom then game.by, game.vy = 2 * bottom - game.by, -game.vy end
  local hits = function(py) return game.by + BALL * S >= py and game.by <= py + PH * S end
  if game.vx < 0 and game.bx <= (LX + PW) * S and game.bx >= (LX - BALL) * S and hits(game.ly) then
    game.bx, game.vx, game.vy = (LX + PW) * S, -game.vx, bounce(game.ly)
  elseif game.vx > 0 and game.bx + BALL * S >= RX * S and game.bx <= (RX + PW) * S and hits(game.ry) then
    game.bx, game.vx, game.vy = (RX - BALL) * S, -game.vx, bounce(game.ry)
  end
  game.frame = game.frame + 1
  if game.bx < -BALL * S then game.sr = game.sr + 1; serve(1)
  elseif game.bx > W * S then game.sl = game.sl + 1; serve(-1) end
end

local function state_hash()
  local h = 17
  for _, v in ipairs({ game.frame, game.ly, game.ry, game.bx, game.by, game.vx, game.vy, game.sl, game.sr }) do
    h = (h * 31 + v % 2147483647) % 2147483647
  end
  return h
end

-- input ----------------------------------------------------------------------------------------

local function my_paddle()
  if cfg.role == "member" then return game.ry end
  return game.ly
end

local function chase(py)
  -- a quarter of every 8 seconds the paddle stands still, so the match also scores and serves
  if game.frame % 480 < 120 then return 0 end
  local centre = py + HALF_PADDLE
  local target = game.by + HALF_BALL
  if centre < target - 4 * S then return 2 end
  if centre > target + 4 * S then return 1 end
  return 0
end

local function local_bits()
  if cfg.auto then return chase(my_paddle()) end
  local up, down = love.keyboard.isDown("up"), love.keyboard.isDown("down")
  -- every gamepad: the first joystick of a console is the raw device, which Lume holds and which
  -- says nothing; the Lume gamepad comes after it
  for _, pad in ipairs(love.joystick.getJoysticks()) do
    if pad:isGamepad() then
      up = up or pad:isGamepadDown("dpup")
      down = down or pad:isGamepadDown("dpdown")
    end
  end
  return (up and 1 or 0) + (down and 2 or 0)
end

-- the connection -------------------------------------------------------------------------------

local function send(line)
  net.outbuf = net.outbuf .. line .. "\n"
end

local function lost(why)
  if net.state ~= "lost" then log("connection lost: " .. why) end
  net.state = "lost"
  if net.conn then net.conn:close() end
  net.conn = nil
end

local function adopt(conn)
  conn:settimeout(0)
  conn:setoption("tcp-nodelay", true)
  net.conn = conn
  net.state = "hello"
  send(PROTOCOL)
  log("connected")
end

local function connect()
  if cfg.role == "center" then
    if not net.server then
      local srv, err = socket.bind("*", cfg.port)
      if not srv then log("bind failed: " .. tostring(err)); return end
      srv:settimeout(0)
      net.server = srv
      log("listening on port " .. cfg.port)
    end
    local c = net.server:accept()
    if c then adopt(c) end
  else
    local now = love.timer.getTime()
    if now < net.next_try then return end
    net.next_try = now + 1
    local c = socket.tcp()
    c:settimeout(0.2)
    if c:connect(cfg.host, cfg.port) then adopt(c) else c:close() end
  end
end

local function on_line(line)
  local kind, a, b = line:match("^(%u+)%s*(%-?%d*)%s*(%-?%d*)$")
  if line == PROTOCOL then
    net.hello_in = true
  elseif kind == "I" then
    inputs.theirs[tonumber(a)] = tonumber(b)
  elseif kind == "H" then
    local f, h = tonumber(a), tonumber(b)
    stats.theirs[f] = h
  elseif kind == "BYE" then
    net.bye = true
  else
    log("unknown line from the other console")
  end
end

local function pump()
  if not net.conn then return end
  if #net.outbuf > 0 then
    local last, err, partial = net.conn:send(net.outbuf)
    local sent = last or partial or 0
    net.outbuf = net.outbuf:sub(sent + 1)
    if err == "closed" then return lost("closed while sending") end
  end
  while net.conn do
    local data, err, partial = net.conn:receive(8192)
    local chunk = data or partial
    if chunk and #chunk > 0 then net.inbuf = net.inbuf .. chunk end
    if err == "closed" then
      if net.bye then net.state = "ended"; net.conn:close(); net.conn = nil else lost("closed") end
      break
    end
    if not data then break end
  end
  for line in net.inbuf:gmatch("([^\n]*)\n") do on_line(line) end
  net.inbuf = net.inbuf:match("[^\n]*$")
  if net.state == "hello" and net.hello_in then
    net.state = "playing"
    stats.start = love.timer.getTime()
    log("match started as " .. cfg.role)
  end
end

local function compare_hashes()
  for f, h in pairs(stats.theirs) do
    local mine = stats.mine[f]
    if mine then
      if mine == h then stats.hashes = stats.hashes + 1
      else stats.desync = stats.desync + 1; log("desync at frame " .. f) end
      stats.mine[f], stats.theirs[f] = nil, nil
    end
  end
end

-- the result -----------------------------------------------------------------------------------

local function write_result(final)
  local f = io.open(RESULT_FILE, "w")
  if not f then return end
  local played = stats.start and (love.timer.getTime() - stats.start) or 0
  local mean = played > 0 and stats.shown / played or 0
  f:write(string.format(
    "role=%s peer=%s frames=%d played_s=%.1f fps=%.1f fps_last=%.1f wait_ms=%d hashes=%d desync=%d score=%d:%d paddles=%d:%d done=%d\n",
    cfg.role or "alone", net.state, game.frame, played, mean, stats.fps, math.floor(stats.wait * 1000),
    stats.hashes, stats.desync, game.sl, game.sr, idiv(game.ly, S), idiv(game.ry, S), final and 1 or 0))
  f:close()
end

-- LÖVE -----------------------------------------------------------------------------------------

function love.load()
  read_config()
  new_game()
  love.graphics.setFont(love.graphics.newFont(16))
  if cfg.role then
    net.state = "waiting"
    log("match as " .. cfg.role .. " with " .. cfg.host .. ":" .. cfg.port)
  end
end

local function step_alone()
  local mine = local_bits()
  simulate(mine, chase(game.ry))
end

local function step_linked()
  while inputs.send_next <= game.frame + DELAY do
    local bits = local_bits()
    inputs.mine[inputs.send_next] = bits
    send("I " .. inputs.send_next .. " " .. bits)
    inputs.send_next = inputs.send_next + 1
  end
  local f = game.frame
  local theirs = f < DELAY and 0 or inputs.theirs[f]
  if theirs == nil then return false end
  local mine = f < DELAY and 0 or inputs.mine[f]
  if cfg.role == "center" then simulate(mine, theirs) else simulate(theirs, mine) end
  inputs.mine[f], inputs.theirs[f] = nil, nil
  if game.frame % HASH_EVERY == 0 then
    local h = state_hash()
    stats.mine[game.frame] = h
    send("H " .. game.frame .. " " .. h)
  end
  return true
end

function love.update(dt)
  if cfg.role and (net.state == "waiting" or net.state == "lost") and not net.conn then connect() end
  pump()
  local playing = not cfg.role or net.state == "playing"
  if playing and not stats.done then
    acc = math.min(acc + dt, 0.25)
    while acc >= STEP do
      if cfg.role then
        if not step_linked() then stats.wait = stats.wait + dt; acc = STEP; break end
      else
        step_alone()
      end
      acc = acc - STEP
    end
    if cfg.seconds and game.frame >= cfg.seconds * 60 then
      stats.done = true
      if net.conn then send("BYE"); pump() end
      compare_hashes()
      write_result(true)
      love.event.quit()
      return
    end
  end
  pump()
  compare_hashes()
  stats.fps_frames = stats.fps_frames + 1
  stats.fps_time = stats.fps_time + dt
  if stats.fps_time >= 1 then
    stats.fps = stats.fps_frames / stats.fps_time
    stats.fps_frames, stats.fps_time = 0, 0
  end
  local now = love.timer.getTime()
  if now >= stats.write_at then
    stats.write_at = now + 1
    write_result(false)
  end
end

local function status_text()
  if not cfg.role then return "Alone against the console" end
  if net.state == "waiting" then
    if cfg.role == "center" then return "Waiting for the other console" end
    return "Looking for the other console"
  end
  if net.state == "hello" then return "Connecting" end
  if net.state == "lost" then return "The other console left" end
  if net.state == "ended" then return "Match over" end
  return string.format("%s  %.0f fps  checks %d  desync %d", cfg.role, stats.fps, stats.hashes, stats.desync)
end

function love.draw()
  if stats.start and not stats.done then stats.shown = stats.shown + 1 end
  love.graphics.clear(0.05, 0.05, 0.08)
  love.graphics.setColor(0.3, 0.3, 0.35)
  for y = 0, H, 24 do love.graphics.rectangle("fill", W / 2 - 1, y, 2, 12) end
  love.graphics.setColor(1, 1, 1)
  love.graphics.rectangle("fill", LX, game.ly / S, PW, PH)
  love.graphics.rectangle("fill", RX, game.ry / S, PW, PH)
  love.graphics.rectangle("fill", game.bx / S, game.by / S, BALL, BALL)
  love.graphics.printf(game.sl .. "   " .. game.sr, 0, 16, W, "center")
  love.graphics.setColor(0.7, 0.7, 0.75)
  love.graphics.printf(status_text(), 0, H - 28, W, "center")
end

function love.quit()
  if stats.done then return false end
  stats.done = true
  if net.conn then send("BYE"); pump() end
  write_result(true)
  return false
end
