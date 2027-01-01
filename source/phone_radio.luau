-- SPDX-License-Identifier: AGPL-3.0-only
-- phone_radio.luau: loads the logo of the station phone_station.asi puts on the wheel for PhoneRadio.exe and tells it (through vise.log)
-- which station the car plays and how loud it should be. Changes nothing else in the game.
-- at=<station code>,<loudness>,<direction -100 left .. 100 right>; 100 in the car, then fading with the distance after getting out.
-- The station code (the same as in phone_station.asi) and its picture. The game's own stations stay as they are.
local STATIONS = { { 0xad6a81fd, "phone_radio.png" } }
local CHECK_S = 0.15
local OUTSIDE, REACH = 55, 25 -- loudness beside the car (%), metres until it is silent

local loaded = 0
local done = false
local since, tries = 0, 0
local last = ""
local last_level = 0
local car: any, car_code = nil, 0 -- the car last sat in, and its station

local function say(text: string)
    vise.log("[phone-radio] " .. text)
end
local function game(name: string, sig: string, ...: any): (any, any, any)
    local ok, a, b, c = pcall(vise.native.call, name, sig, ...)
    if not ok then return nil end
    return a, b, c
end

local function add()
    local ui = vise.gameui
    if not ui or not ui.picture_load then
        done = true
        say("this VISE loads no pictures")
    else
        tries += 1
        local s = STATIONS[loaded + 1]
        local got, key, why = pcall(ui.picture_load, s[2], (string.gsub(s[2], "%.png$", "_tile")))
        if got and key then
            loaded += 1
            tries = 0
            say("logo " .. loaded .. " " .. tostring(key))
            done = loaded == #STATIONS
        elseif tries == 1 or tries == 60 then
            say("no picture yet: " .. tostring(if got then why else key))
            done = tries >= 60
        end
    end
    if done then
        for i, s in STATIONS do say(string.format("station %d key=0x%08X", i, s[1])) end
    end
end

-- "Off" is believed only from a call that has also said "on" since the game started: one of them
-- may be about another radio (the headphones on foot) and never say anything else.
local proven: { [string]: boolean } = {}
local seen = ""
local function radio_off(veh: any): boolean
    local answers: { [string]: any } = { me = game("AUDIO::_GET_LOCAL_PLAYER_RADIO_IS_ON", "->b") }
    if veh ~= nil and vise.native.handle_valid(veh) then answers.car = game("AUDIO::_GET_ENTITY_RADIO_IS_ON", "h->b", veh) end
    local off = false
    for _, k in { "me", "car" } do
        if answers[k] == true then proven[k] = true end
        if answers[k] == false and proven[k] then off = true end
    end
    local text = "radio me " .. tostring(answers.me) .. " car " .. tostring(answers.car)
    if text ~= seen then seen = text say(text) end
    return off
end

-- The way the car lies from where the camera looks: -100 left, 100 right.
local function side(ped: any, dx: number, dy: number): number
    local _, _, h = game("CAMERA::GET_GAMEPLAY_CAM_ROT", "i32->v3", 2)
    if type(h) ~= "number" then h = game("ENTITY::GET_ENTITY_HEADING", "h->f32", ped) end
    local far = math.sqrt(dx * dx + dy * dy)
    if type(h) ~= "number" or far < 1 then return 0 end
    local r = math.rad(h)
    return math.floor((dx * math.cos(r) + dy * math.sin(r)) / far * 10 + 0.5) * 10
end

local function now(): (number, number, number)
    local ped = game("PLAYER::PLAYER_PED_ID", "->h")
    if ped == nil or not vise.native.handle_valid(ped) then return 0, 0, 0 end
    if game("PED::IS_PED_IN_ANY_VEHICLE", "h,b,b,b->b", ped, false, false, false) == true then
        local code = game("AUDIO::_GET_PLAYER_RADIO_STATION_HASH", "->u32")
        local veh = game("PED::GET_VEHICLE_PED_IS_USING", "h,b->h", ped, false)
        code = if type(code) == "number" then code % 4294967296 else 0
        -- the game keeps the last station when the radio is switched off
        if radio_off(veh) then code = 0 end
        car = if code ~= 0 and veh ~= nil and vise.native.handle_valid(veh) then veh else nil
        car_code = code
        return code, if code ~= 0 then 100 else 0, 0
    end
    if car == nil then return 0, 0, 0 end
    if game("ENTITY::DOES_ENTITY_EXIST", "h->b", car) ~= true then car = nil return 0, 0, 0 end
    local x, y, z = game("ENTITY::GET_ENTITY_COORDS", "h,b->v3", ped, true)
    local a, b, c = game("ENTITY::GET_ENTITY_COORDS", "h,b->v3", car, true)
    if type(x) ~= "number" or type(a) ~= "number" then return 0, 0, 0 end
    local d = math.sqrt((x - a) ^ 2 + (y - b) ^ 2 + (z - c) ^ 2)
    if d > REACH * 3 then car = nil end
    return car_code, math.floor(OUTSIDE * math.max(0, 1 - d / REACH) / 3 + 0.5) * 3, side(ped, a - x, b - y)
end

-- Keys PhoneRadio.exe can use, only in a car with the radio on; its settings say what each one does.
local KEYS = { 0x22, 0x21, 0xDC, 0xBB, 0xBD, 0x2E, 0xDB, 0xDD, 0xBA, 0xDE, 0xBF, 0x23, 0x24, 0x13 }
local held: { [number]: boolean } = {}
local presses, repeat_at, clock = 0, 0, 0
local function keys(dt: number)
    clock += dt
    for i, vk in KEYS do
        local ok, down = pcall(vise.input.is_key_down, vk)
        down = ok and down == true
        local again = down and held[vk] and clock >= repeat_at
        if down and (not held[vk] or again) then
            repeat_at = clock + (if again then 0.12 else 0.4)
            presses += 1
            say("key=" .. vk .. (if again then "r" else "") .. ";" .. presses)
        end
        held[vk] = down
    end
end

-- ctx=<people talk in a story scene>,<police stars>,<night>,<car model>
local told, beat = "", 0
local function around()
    beat += 1
    if beat % 3 ~= 0 then return end
    local ped = game("PLAYER::PLAYER_PED_ID", "->h")
    if ped == nil or not vise.native.handle_valid(ped) then return end
    local talk = game("AUDIO::_IS_ANY_SCRIPTED_CONVERSATION_PLAYING", "->b") == true
    local stars = game("PLAYER::GET_PLAYER_WANTED_LEVEL", "h->i32", ped)
    local hour = game("CLOCK::GET_CLOCK_HOURS", "->i32")
    local model = if car ~= nil then game("ENTITY::GET_ENTITY_MODEL", "h->u64", car) else nil
    local text = string.format("ctx=%d,%d,%d,%s;", if talk then 1 else 0, if type(stars) == "number" then math.clamp(stars, 0, 9) else 0,
        if type(hour) == "number" and (hour >= 20 or hour < 5) then 1 else 0, string.gsub(tostring(model or "-"), "[^%w]", ""))
    if text ~= told then told = text say(text) end
end

vise.on_tick(function(dt: number)
    local step = if type(dt) == "number" then dt else 0.03
    if last_level == 100 then keys(step) end
    since += step
    if since < CHECK_S or not vise.native.available() then return end
    if not done and since < (if tries == 0 then CHECK_S else 2) then return end
    since = 0
    if not done then add() return end
    local code, level, way = now()
    around()
    local text = string.format("at=%.0f,%d,%d;", code, level, way)
    if text ~= last then
        last = text
        last_level = level
        say(text)
    end
end)

if type(vise.on_unload) == "function" then
    vise.on_unload(function(reason: any)
        say("at=0,0;")
    end)
end
