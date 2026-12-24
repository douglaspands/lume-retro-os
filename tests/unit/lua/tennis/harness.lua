-- The small test runner of the Lume Tennis tests (tests/unit/test_love_tennis.py runs them):
--   luajit <file>_test.lua <folder of the game>
-- case(name, fn) prints "ok <name>" or "FAIL <name>: <why>"; tell(key, value) prints a value that
-- the Python side compares with its own constants.

package.path = arg[1] .. "/?.lua;" .. package.path

local h = {}

function h.case(name, fn)
  local ok, err = xpcall(fn, function(e) return debug.traceback(tostring(e), 2) end)
  if ok then print("ok " .. name)
  else print("FAIL " .. name .. ": " .. err:gsub("\n%s*", " | ")) end
end

function h.tell(key, value) print("value " .. key .. " " .. tostring(value)) end

function h.eq(got, want, what)
  if got ~= want then
    error(string.format("%s: got %s, expected %s", what or "value", tostring(got), tostring(want)), 2)
  end
end

function h.ok(cond, what) if not cond then error(what or "not true", 2) end end

-- a repeatable generator, so a failure is always the same one
function h.random(seed)
  local x = seed
  return function(n)
    x = (x * 16807) % 2147483647
    return math.floor(x / 7) % n
  end
end

-- buttons of somebody pressing at random: each choice is held for some frames
function h.masher(seed)
  local rnd, bits, left = h.random(seed), 0, 0
  return function()
    if left == 0 then
      left = 1 + rnd(25)
      bits = rnd(16) + (rnd(3) == 0 and 2 ^ (4 + rnd(3)) or 0)
    end
    left = left - 1
    return bits
  end
end

function h.copy(t)
  if type(t) ~= "table" then return t end
  local c = {}
  for k, v in pairs(t) do c[k] = h.copy(v) end
  return c
end

-- every number of a state, as visit(owner, key, path)
function h.walk(t, visit, path)
  for k, v in pairs(t) do
    local p = (path and path .. "." or "") .. tostring(k)
    if type(v) == "table" then h.walk(v, visit, p) else visit(t, k, p) end
  end
end

function h.differs(a, b, path)
  for k, v in pairs(a) do
    local p = (path or "state") .. "." .. tostring(k)
    if type(v) == "table" then
      local d = h.differs(v, b[k], p)
      if d then return d end
    elseif v ~= b[k] then return string.format("%s %s ~= %s", p, tostring(v), tostring(b[k])) end
  end
end

return h
