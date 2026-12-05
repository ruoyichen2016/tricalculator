-- gladius-draw.lua: Self-contained PDF 1.7 vector graphics engine for pcgen-tex.
-- Zero external TeX drawing/box/background package dependencies.
-- Emits pure PDF 1.7 operators via \pdfextension literal and seals dangerous
-- Lua globals before any character data macros are expanded.

local M = {}

local math_cos = math.cos
local math_sin = math.sin
local math_rad = math.rad
local math_min = math.min
local math_max = math.max
local string_format = string.format
local table_concat = table.concat
local tex_sprint = tex.sprint
local scan_int = token.scan_int

-- Cubic Bezier circle approximation constant: 4/3 * tan(pi/8)
local KAPPA = 0.5522847498

local PALETTES = {
  ["neo-arcane"] = {
    canvas      = "0.9804 0.9647 0.9333", -- #FAF6EE Warm Ivory
    card_bg     = "0.9922 0.9843 0.9686", -- #FDFBF7 Light Ivory
    card_band   = "0.9451 0.9176 0.8627", -- #F1EADC Parchment Band
    ink         = "0.1098 0.0980 0.0902", -- #1C1917 Obsidian
    muted       = "0.3412 0.3255 0.3059", -- #57534E Warm Slate
    gold        = "0.6902 0.5529 0.3412", -- #B08D57 Champagne Gold
    gold_dark   = "0.5490 0.4157 0.2118", -- #8C6A36 Burnished Brass
    gold_soft   = "0.8784 0.8157 0.7020", -- #E0D0B3 Pale Gold
    shield_bg   = "0.9608 0.9373 0.8902", -- #F5EFE3 Shield Fill
    alert_bg    = "0.9765 0.9255 0.9294", -- #F9ECED Soft Crimson Tint
    alert_line  = "0.5451 0.1490 0.2078", -- #8B2635 Deep Crimson
    pip_fill    = "0.6902 0.5529 0.3412", -- Champagne Gold
    pip_stroke  = "0.3412 0.3255 0.3059", -- Warm Slate
  },
  ["ink-saver"] = {
    canvas      = "1.0000 1.0000 1.0000", -- #FFFFFF Pure White
    card_bg     = "1.0000 1.0000 1.0000", -- #FFFFFF Pure White
    card_band   = "0.9490 0.9569 0.9647", -- #F2F4F6 Light Gray Band
    ink         = "0.0667 0.0667 0.0667", -- #111111 Crisp Obsidian
    muted       = "0.2941 0.3333 0.3882", -- #4B5563 Slate
    gold        = "0.3922 0.4549 0.5451", -- #64748B Muted Slate
    gold_dark   = "0.2000 0.2549 0.3333", -- #334155 Charcoal
    gold_soft   = "0.7961 0.8353 0.8824", -- #CBD5E1 Soft Rule
    shield_bg   = "0.9765 0.9804 0.9843", -- #F9FAFB Near-White
    alert_bg    = "0.9529 0.9569 0.9647", -- #F3F4F6 Neutral Tint
    alert_line  = "0.1216 0.1608 0.2157", -- #1F2937 Dark Charcoal
    pip_fill    = "0.1216 0.1608 0.2157", -- Dark Charcoal
    pip_stroke  = "0.3922 0.4549 0.5451", -- Muted Slate
  },
}

local active_theme = "neo-arcane"
local sandbox_sealed = false

local function palette()
  return PALETTES[active_theme] or PALETTES["neo-arcane"]
end

local function fmt(n)
  return string_format("%.3f", n)
end

local function emit_literal(ops, page_mode)
  if page_mode then
    tex_sprint("\\pdfextension literal page {" .. ops .. "}")
  else
    tex_sprint("\\pdfextension literal {" .. ops .. "}")
  end
end

-- Build a closed circular path using 4 cubic Bezier segments.
local function circle_path(cx, cy, r)
  local k = r * KAPPA
  return table_concat({
    string_format("%s %s m", fmt(cx + r), fmt(cy)),
    string_format("%s %s %s %s %s %s c", fmt(cx + r), fmt(cy + k), fmt(cx + k), fmt(cy + r), fmt(cx), fmt(cy + r)),
    string_format("%s %s %s %s %s %s c", fmt(cx - k), fmt(cy + r), fmt(cx - r), fmt(cy + k), fmt(cx - r), fmt(cy)),
    string_format("%s %s %s %s %s %s c", fmt(cx - r), fmt(cy - k), fmt(cx - k), fmt(cy - r), fmt(cx), fmt(cy - r)),
    string_format("%s %s %s %s %s %s c h", fmt(cx + k), fmt(cy - r), fmt(cx + r), fmt(cy - k), fmt(cx + r), fmt(cy)),
  }, " ")
end

-- Build a beveled Art-Deco octagonal card path inside [x, x+w] x [y, y+h].
local function beveled_rect_path(x, y, w, h, bev)
  local b = math_min(bev, w * 0.25, h * 0.25)
  return table_concat({
    string_format("%s %s m", fmt(x + b), fmt(y)),
    string_format("%s %s l", fmt(x + w - b), fmt(y)),
    string_format("%s %s l", fmt(x + w), fmt(y + b)),
    string_format("%s %s l", fmt(x + w), fmt(y + h - b)),
    string_format("%s %s l", fmt(x + w - b), fmt(y + h)),
    string_format("%s %s l", fmt(x + b), fmt(y + h)),
    string_format("%s %s l", fmt(x), fmt(y + h - b)),
    string_format("%s %s l h", fmt(x), fmt(y + b)),
  }, " ")
end

-- Build a small diamond path centered at (cx, cy) with half-axes rx, ry.
local function diamond_path(cx, cy, rx, ry)
  return table_concat({
    string_format("%s %s m", fmt(cx), fmt(cy + ry)),
    string_format("%s %s l", fmt(cx + rx), fmt(cy)),
    string_format("%s %s l", fmt(cx), fmt(cy - ry)),
    string_format("%s %s l h", fmt(cx - rx), fmt(cy)),
  }, " ")
end

-- Build a smooth cubic-Bezier arc approximating a circular arc from deg1 to deg2.
local function arc_path(cx, cy, r, deg1, deg2, steps)
  local segs = {}
  local a1 = math_rad(deg1)
  local a2 = math_rad(deg2)
  local n = steps or 6
  local da = (a2 - a1) / n
  local alpha = (4 / 3) * math.tan(da / 4)
  local sx = cx + r * math_cos(a1)
  local sy = cy + r * math_sin(a1)
  segs[#segs + 1] = string_format("%s %s m", fmt(sx), fmt(sy))
  for i = 0, n - 1 do
    local t0 = a1 + i * da
    local t1 = t0 + da
    local x0, y0 = cx + r * math_cos(t0), cy + r * math_sin(t0)
    local x1, y1 = cx + r * math_cos(t1), cy + r * math_sin(t1)
    local c1x = x0 - alpha * r * math_sin(t0)
    local c1y = y0 + alpha * r * math_cos(t0)
    local c2x = x1 + alpha * r * math_sin(t1)
    local c2y = y1 - alpha * r * math_cos(t1)
    segs[#segs + 1] = string_format(
      "%s %s %s %s %s %s c",
      fmt(c1x), fmt(c1y), fmt(c2x), fmt(c2y), fmt(x1), fmt(y1)
    )
  end
  return table_concat(segs, " ")
end

-- Build an authentic medieval Heater-Shield contour centered at (cx, cy).
local function heater_shield_path(cx, cy, w, h)
  local hw = w * 0.5
  local top_y = cy + h * 0.48
  local shoulder_y = cy + h * 0.14
  local bot_y = cy - h * 0.50
  return table_concat({
    string_format("%s %s m", fmt(cx), fmt(top_y + h * 0.04)),
    string_format("%s %s %s %s %s %s c",
      fmt(cx + hw * 0.48), fmt(top_y + h * 0.04),
      fmt(cx + hw * 0.85), fmt(top_y),
      fmt(cx + hw), fmt(top_y - h * 0.04)),
    string_format("%s %s l", fmt(cx + hw), fmt(shoulder_y)),
    string_format("%s %s %s %s %s %s c",
      fmt(cx + hw), fmt(cy - h * 0.18),
      fmt(cx + hw * 0.52), fmt(cy - h * 0.38),
      fmt(cx), fmt(bot_y)),
    string_format("%s %s %s %s %s %s c",
      fmt(cx - hw * 0.52), fmt(cy - h * 0.38),
      fmt(cx - hw), fmt(cy - h * 0.18),
      fmt(cx - hw), fmt(shoulder_y)),
    string_format("%s %s l", fmt(cx - hw), fmt(top_y - h * 0.04)),
    string_format("%s %s %s %s %s %s c h",
      fmt(cx - hw * 0.85), fmt(top_y),
      fmt(cx - hw * 0.48), fmt(top_y + h * 0.04),
      fmt(cx), fmt(top_y + h * 0.04)),
  }, " ")
end

function M.set_theme(name)
  if PALETTES[name] then
    active_theme = name
  else
    active_theme = "neo-arcane"
  end
end

-- Wall 2: Seal Lua standard I/O, OS, debugging, dynamic loading, package/require
-- caches, FFI, and filesystem globals BEFORE any character data macros are expanded.
function M.seal_sandbox()
  if sandbox_sealed then
    return
  end
  sandbox_sealed = true

  if package then
    if type(package.loaded) == "table" then
      for _, mod_name in ipairs({
        "os", "io", "debug", "lfs", "kpse", "ffi", "package",
        "socket", "mime", "ltn12", "gzip", "zlib", "zip",
      }) do
        package.loaded[mod_name] = nil
      end
    end
    if type(package.preload) == "table" then
      for k in pairs(package.preload) do
        package.preload[k] = nil
      end
    end
    if type(package.searchers) == "table" then
      for k in pairs(package.searchers) do
        package.searchers[k] = nil
      end
    end
    if type(package.loaders) == "table" then
      for k in pairs(package.loaders) do
        package.loaders[k] = nil
      end
    end
    package.loadlib = nil
  end

  if type(tex) == "table" then
    tex.enableprimitives = nil
  end
  if type(resolvers) == "table" then
    resolvers.loadbinfile = nil
    resolvers.findfile = nil
    resolvers.findbinfile = nil
  end

  os = nil
  io = nil
  debug = nil
  dofile = nil
  loadfile = nil
  load = nil
  loadstring = nil
  lfs = nil
  kpse = nil
  ffi = nil
  require = nil
  package = nil
  gladius_draw = nil
end

-- Register fixed-signature integer-argument PDF vector callbacks into LuaTeX's
-- function table so gladius-sheet.cls can seal ALL arbitrary-string Lua execution
-- (\directlua, \latelua, \gladius@lua, tex_directlua:D, lua_now:n) before \begin{document}.
function M.register_callbacks()
  local ft = lua.get_functions_table()
  ft[9001] = function()
    M.draw_page_background()
  end
  ft[9002] = function()
    M.draw_orbital_ability_arc()
  end
  ft[9003] = function()
    M.draw_combat_triptych()
  end
  ft[9004] = function()
    local w = scan_int()
    M.draw_section_divider(w)
  end
  ft[9005] = function()
    local total = scan_int()
    local filled = scan_int()
    M.draw_slot_pips(total, filled)
  end
  ft[9006] = function()
    local w = scan_int()
    local h = scan_int()
    M.draw_card_header(w, h)
  end
  ft[9007] = function()
    local w = scan_int()
    local h = scan_int()
    M.draw_suppressed_frame(w, h)
  end
end

-- Full-page Neo-Arcane / Ink-Saver background canvas + Art-Deco corner flourishes.
-- US Letter: 612pt x 792pt.
function M.draw_page_background()
  local p = palette()
  local W, H = 612.0, 792.0
  local m1, m2 = 16.0, 20.5
  local bev1, bev2 = 10.0, 7.5
  local ops = { "q" }

  -- Canvas fill (#FAF6EE for NeoArcane, #FFFFFF for InkSaver)
  ops[#ops + 1] = string_format("%s rg 0 0 %s %s re f", p.canvas, fmt(W), fmt(H))

  -- Outer & inner double-rule Art-Deco border frames
  ops[#ops + 1] = string_format("%s RG 0.95 w %s S", p.gold, beveled_rect_path(m1, m1, W - 2 * m1, H - 2 * m1, bev1))
  ops[#ops + 1] = string_format("%s RG 0.45 w %s S", p.gold_dark, beveled_rect_path(m2, m2, W - 2 * m2, H - 2 * m2, bev2))

  -- Art-Deco corner flourish brackets & diamond studs
  local corners = {
    { m1, m1, 1, 1 },
    { W - m1, m1, -1, 1 },
    { m1, H - m1, 1, -1 },
    { W - m1, H - m1, -1, -1 },
  }
  ops[#ops + 1] = string_format("%s RG %s rg 0.75 w", p.gold_dark, p.gold)
  for _, c in ipairs(corners) do
    local cx, cy, dx, dy = c[1], c[2], c[3], c[4]
    -- Outer stepped Art-Deco L-bracket
    ops[#ops + 1] = string_format(
      "%s %s m %s %s l %s %s l S",
      fmt(cx + dx * 2), fmt(cy + dy * 24),
      fmt(cx + dx * 2), fmt(cy + dy * 2),
      fmt(cx + dx * 24), fmt(cy + dy * 2)
    )
    -- Inner diagonal Art-Deco accent chevron
    ops[#ops + 1] = string_format(
      "%s %s m %s %s l S",
      fmt(cx + dx * 10), fmt(cy + dy * 2),
      fmt(cx + dx * 2), fmt(cy + dy * 10)
    )
    -- Corner diamond stud
    ops[#ops + 1] = diamond_path(cx + dx * 12, cy + dy * 12, 2.4, 2.4) .. " B"
  end

  -- Top & bottom center filigree lozenge ornaments
  ops[#ops + 1] = string_format("%s rg %s RG 0.55 w", p.gold, p.gold_dark)
  ops[#ops + 1] = diamond_path(W * 0.5, H - m1, 5.0, 2.8) .. " B"
  ops[#ops + 1] = diamond_path(W * 0.5, m1, 5.0, 2.8) .. " B"
  ops[#ops + 1] = diamond_path(W * 0.5 - 11.0, H - m1, 2.2, 1.5) .. " f"
  ops[#ops + 1] = diamond_path(W * 0.5 + 11.0, H - m1, 2.2, 1.5) .. " f"
  ops[#ops + 1] = diamond_path(W * 0.5 - 11.0, m1, 2.2, 1.5) .. " f"
  ops[#ops + 1] = diamond_path(W * 0.5 + 11.0, m1, 2.2, 1.5) .. " f"

  ops[#ops + 1] = "Q"
  emit_literal(table_concat(ops, " "), true)
end

-- Page 1 centerpiece: 6-Medallion Orbital Ability Arc + Bezier-clipped portrait frame.
-- Coordinate space matches \begin{picture}(216,174) with \unitlength=1pt.
function M.draw_orbital_ability_arc()
  local p = palette()
  local cx, cy = 108.0, 74.0
  local r_port = 34.0
  local r_orb = 76.0
  local r_med = 21.5
  local angles = { 195, 153, 111, 69, 27, -15 }
  local ops = { "q" }

  -- Subtle orbital halo guide arcs (double Art-Deco hairline)
  ops[#ops + 1] = string_format("%s RG 0.55 w [2.5 2.0] 0 d %s S [] 0 d", p.gold_soft, arc_path(cx, cy, r_orb + 5.0, -22, 202, 8))
  ops[#ops + 1] = string_format("%s RG 0.90 w %s S", p.gold, arc_path(cx, cy, r_orb, -15, 195, 8))
  ops[#ops + 1] = string_format("%s RG 0.45 w %s S", p.gold_soft, arc_path(cx, cy, r_port + 9.0, -25, 205, 8))

  -- Radial connector spokes from portrait bezel to each ability medallion
  ops[#ops + 1] = string_format("%s RG 0.65 w", p.gold)
  for _, deg in ipairs(angles) do
    local a = math_rad(deg)
    local x0 = cx + (r_port + 4.0) * math_cos(a)
    local y0 = cy + (r_port + 4.0) * math_sin(a)
    local x1 = cx + (r_orb - r_med) * math_cos(a)
    local y1 = cy + (r_orb - r_med) * math_sin(a)
    ops[#ops + 1] = string_format("%s %s m %s %s l S", fmt(x0), fmt(y0), fmt(x1), fmt(y1))
  end

  -- Bezier-clipped circular portrait backdrop with Art-Deco starburst rays
  ops[#ops + 1] = "q"
  ops[#ops + 1] = circle_path(cx, cy, r_port) .. " W n"
  ops[#ops + 1] = string_format("%s rg %s %s %s %s re f", p.card_band, fmt(cx - r_port), fmt(cy - r_port), fmt(r_port * 2), fmt(r_port * 2))
  ops[#ops + 1] = string_format("%s RG 0.45 w", p.gold_soft)
  for i = 0, 15 do
    local a = math_rad(i * 22.5)
    local rx0 = cx + 8.0 * math_cos(a)
    local ry0 = cy + 8.0 * math_sin(a)
    local rx1 = cx + (r_port + 2.0) * math_cos(a)
    local ry1 = cy + (r_port + 2.0) * math_sin(a)
    ops[#ops + 1] = string_format("%s %s m %s %s l S", fmt(rx0), fmt(ry0), fmt(rx1), fmt(ry1))
  end
  ops[#ops + 1] = string_format("%s rg %s f", p.card_bg, circle_path(cx, cy, r_port - 8.5))
  ops[#ops + 1] = string_format("%s RG 0.45 w %s S", p.gold, circle_path(cx, cy, r_port - 8.5))
  ops[#ops + 1] = "Q"

  -- Portrait double bezel ring + 4 cardinal diamond studs
  ops[#ops + 1] = string_format("%s RG 1.35 w %s S", p.gold_dark, circle_path(cx, cy, r_port))
  ops[#ops + 1] = string_format("%s RG 0.65 w %s S", p.gold, circle_path(cx, cy, r_port + 3.5))
  ops[#ops + 1] = string_format("%s rg %s RG 0.45 w", p.gold, p.gold_dark)
  for _, deg in ipairs({ 0, 90, 180, 270 }) do
    local a = math_rad(deg)
    ops[#ops + 1] = diamond_path(cx + (r_port + 3.5) * math_cos(a), cy + (r_port + 3.5) * math_sin(a), 2.5, 2.5) .. " B"
  end

  -- Bottom nameplate ribbon under portrait
  ops[#ops + 1] = string_format("%s rg %s RG 0.70 w %s B", p.card_bg, p.gold_dark, beveled_rect_path(cx - 42.0, 12.0, 84.0, 16.0, 4.0))

  -- Six orbital ability medallions
  for _, deg in ipairs(angles) do
    local a = math_rad(deg)
    local mx = cx + r_orb * math_cos(a)
    local my = cy + r_orb * math_sin(a)
    -- Outer medallion fill + double rim
    ops[#ops + 1] = string_format("%s rg %s RG 1.05 w %s B", p.card_bg, p.gold_dark, circle_path(mx, my, r_med))
    ops[#ops + 1] = string_format("%s RG 0.45 w %s S", p.gold, circle_path(mx, my, r_med - 2.6))
    -- Small bottom score pill
    ops[#ops + 1] = string_format("%s rg %s RG 0.55 w %s B", p.card_band, p.gold_dark, beveled_rect_path(mx - 12.5, my - r_med - 2.5, 25.0, 10.5, 2.5))
  end

  ops[#ops + 1] = "Q"
  emit_literal(table_concat(ops, " "), false)
end

-- Page 1 Combat Triptych: Initiative wing + Heater-Shield AC emblem + Speed wing.
-- Coordinate space matches \begin{picture}(216,74) with \unitlength=1pt.
function M.draw_combat_triptych()
  local p = palette()
  local ops = { "q" }

  -- Left wing: Initiative beveled card
  ops[#ops + 1] = string_format("%s rg %s RG 0.85 w %s B", p.card_bg, p.gold, beveled_rect_path(2.0, 12.0, 68.0, 50.0, 6.0))
  ops[#ops + 1] = string_format("%s rg 6.0 48.0 60.0 11.5 re f", p.card_band)
  ops[#ops + 1] = string_format("%s RG 0.45 w 6.0 48.0 m 66.0 48.0 l S", p.gold)

  -- Right wing: Speed beveled card
  ops[#ops + 1] = string_format("%s rg %s RG 0.85 w %s B", p.card_bg, p.gold, beveled_rect_path(146.0, 12.0, 68.0, 50.0, 6.0))
  ops[#ops + 1] = string_format("%s rg 150.0 48.0 60.0 11.5 re f", p.card_band)
  ops[#ops + 1] = string_format("%s RG 0.45 w 150.0 48.0 m 210.0 48.0 l S", p.gold)

  -- Connecting Art-Deco horizontal bars into shield flanks
  ops[#ops + 1] = string_format("%s RG 0.85 w 70.0 37.0 m 77.0 37.0 l S 139.0 37.0 m 146.0 37.0 l S", p.gold_dark)

  -- Centerpiece: Medieval Heater-Shield AC emblem
  local scx, scy = 108.0, 38.0
  ops[#ops + 1] = string_format("%s rg %s RG 1.45 w %s B", p.shield_bg, p.gold_dark, heater_shield_path(scx, scy, 62.0, 66.0))
  ops[#ops + 1] = string_format("%s RG 0.55 w %s S", p.gold, heater_shield_path(scx, scy, 54.0, 58.0))
  -- Shield boss crown diamond
  ops[#ops + 1] = string_format("%s rg %s RG 0.45 w %s B", p.gold, p.gold_dark, diamond_path(scx, scy + 33.0, 3.2, 3.2))

  ops[#ops + 1] = "Q"
  emit_literal(table_concat(ops, " "), false)
end

-- Decorative horizontal Art-Deco section divider of given width in pt.
function M.draw_section_divider(width_pt)
  local p = palette()
  local w = tonumber(width_pt) or 200.0
  local mid = w * 0.5
  local y = 3.5
  local ops = {
    "q",
    string_format("%s RG 0.70 w 0 %s m %s %s l S", p.gold, fmt(y), fmt(math_max(0, mid - 9.0)), fmt(y)),
    string_format("%s RG 0.70 w %s %s m %s %s l S", p.gold, fmt(math_min(w, mid + 9.0)), fmt(y), fmt(w), fmt(y)),
    string_format("%s rg %s RG 0.55 w %s B", p.gold, p.gold_dark, diamond_path(mid, y, 4.5, 2.6)),
    "Q",
  }
  emit_literal(table_concat(ops, " "), false)
end

-- Inline PDF 1.7 vector spell-slot / resource pips (diamonds).
-- total: max slots; filled: filled/ready pips; capped at 10 drawn glyphs.
function M.draw_slot_pips(total, filled)
  local p = palette()
  local t = math_max(0, math_min(10, math.floor(tonumber(total) or 0)))
  local f = math_max(0, math_min(t, math.floor(tonumber(filled) or 0)))
  if t == 0 then
    return
  end
  local step = 8.2
  local r = 2.7
  local cy = 3.2
  local ops = { "q" }
  for i = 0, t - 1 do
    local cx = 3.4 + i * step
    if i < f then
      ops[#ops + 1] = string_format("%s rg %s RG 0.55 w %s B", p.pip_fill, p.gold_dark, diamond_path(cx, cy, r, r))
    else
      ops[#ops + 1] = string_format("%s rg %s RG 0.65 w %s B", p.card_bg, p.pip_stroke, diamond_path(cx, cy, r, r))
    end
  end
  ops[#ops + 1] = "Q"
  emit_literal(table_concat(ops, " "), false)
end

-- Framed Art-Deco card header bar / top corner accents (width in pt).
function M.draw_card_header(width_pt, height_pt)
  local p = palette()
  local w = tonumber(width_pt) or 200.0
  local h = tonumber(height_pt) or 15.0
  local ops = {
    "q",
    string_format("%s rg %s RG 0.65 w %s B", p.card_band, p.gold, beveled_rect_path(0, 0, w, h, 3.5)),
    string_format("%s rg %s f", p.gold_dark, diamond_path(7.5, h * 0.5, 2.3, 2.3)),
    string_format("%s rg %s f", p.gold_dark, diamond_path(w - 7.5, h * 0.5, 2.3, 2.3)),
    "Q",
  }
  emit_literal(table_concat(ops, " "), false)
end

-- Distinctive [Domain Suppressed] security watermark frame (width, height in pt).
function M.draw_suppressed_frame(width_pt, height_pt)
  local p = palette()
  local w = tonumber(width_pt) or 200.0
  local h = tonumber(height_pt) or 36.0
  local ops = {
    "q",
    string_format("%s rg %s RG 1.10 w %s B", p.alert_bg, p.alert_line, beveled_rect_path(0, 0, w, h, 4.0)),
    "q",
    beveled_rect_path(1.5, 1.5, w - 3.0, h - 3.0, 3.0) .. " W n",
    string_format("%s RG 0.30 w [3 3] 0 d", p.alert_line),
  }
  local x = -h
  while x < w + h do
    ops[#ops + 1] = string_format("%s 0 m %s %s l S", fmt(x), fmt(x + h), fmt(h))
    x = x + 18.0
  end
  ops[#ops + 1] = "[] 0 d Q Q"
  emit_literal(table_concat(ops, " "), false)
end

return M
