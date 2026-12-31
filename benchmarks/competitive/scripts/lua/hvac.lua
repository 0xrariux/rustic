local function init() return 3,false,false end
local function is_night(hour) return hour >= 22 or hour < 6 end
local function heat_target(hour)
    if is_night(hour) then return 21.0 - 2.0 end
    return 21.0
end
local function want_heat(t,target,heating)
    if heating then return t < target end
    return t < target - 0.5
end
local function want_cool(t,cooling)
    if cooling then return t > 21.0 end
    return t > 21.0 + 0.5
end
local function all_off()
    relay_send("hvac",0,false)
    relay_send("hvac",1,false)
    relay_send("hvac",2,false)
end
local function tick(hour,mode,heating,cooling)
    local t,age,known = sensor("room_temp")
    if not known or age > 120 then
        all_off()
        log("room_temp unknown; holding HVAC idle")
        return mode,false,false
    end
    local heat,cool = false,false
    if mode == 1 then heat = want_heat(t,heat_target(hour),heating)
    elseif mode == 2 then cool = want_cool(t,cooling)
    elseif mode == 3 then
        if want_heat(t,heat_target(hour),heating) then heat = true
        elseif want_cool(t,cooling) then cool = true end
    end
    assert(not (heat and cool),"heat and cool requested together")
    relay_send("hvac",0,heat)
    relay_send("hvac",1,cool)
    relay_send("hvac",2,heat or cool)
    return mode,heat,cool
end
local function parse_mode(name)
    if name == "heat" then return 1
    elseif name == "cool" then return 2
    elseif name == "auto" then return 3 end
    return 0
end
local function command(mode,heating,cooling,cmd)
    if cmd == "mode off" then return parse_mode("off"),heating,cooling end
    if cmd == "mode heat" then return parse_mode("heat"),heating,cooling end
    if cmd == "mode cool" then return parse_mode("cool"),heating,cooling end
    if cmd == "mode auto" then return parse_mode("auto"),heating,cooling end
    log("unknown command")
    return mode,heating,cooling
end
return tick,init,command
