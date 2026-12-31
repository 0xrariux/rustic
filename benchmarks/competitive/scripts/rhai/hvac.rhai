fn init() { [3,false,false] }

fn is_night(hour) { hour >= 22 || hour < 6 }
fn heat_target(hour) {
    if is_night(hour) { 21.0 - 2.0 } else { 21.0 }
}
fn want_heat(t, target, heating) {
    if heating { t < target } else { t < target - 0.5 }
}
fn want_cool(t, cooling) {
    if cooling { t > 21.0 } else { t > 21.0 + 0.5 }
}
fn all_off() {
    relay_send("hvac",0,false);
    relay_send("hvac",1,false);
    relay_send("hvac",2,false);
}
fn tick(hour, mode, heating, cooling) {
    let r = sensor("room_temp");
    if !r[2] || r[1] > 120 {
        all_off();
        log("room_temp unknown; holding HVAC idle");
        return [mode,false,false];
    }
    let t = r[0];
    let heat = false;
    let cool = false;
    if mode == 1 {
        heat = want_heat(t,heat_target(hour),heating);
    } else if mode == 2 {
        cool = want_cool(t,cooling);
    } else if mode == 3 {
        if want_heat(t,heat_target(hour),heating) { heat = true; }
        else if want_cool(t,cooling) { cool = true; }
    }
    if heat && cool { throw "heat and cool requested together"; }
    relay_send("hvac",0,heat);
    relay_send("hvac",1,cool);
    relay_send("hvac",2,heat || cool);
    [mode,heat,cool]
}

fn parse_mode(name) {
    if name == "heat" { 1 } else if name == "cool" { 2 } else if name == "auto" { 3 } else { 0 }
}
fn command(mode, heating, cooling, cmd) {
    if cmd == "mode off" { return [parse_mode("off"),heating,cooling]; }
    if cmd == "mode heat" { return [parse_mode("heat"),heating,cooling]; }
    if cmd == "mode cool" { return [parse_mode("cool"),heating,cooling]; }
    if cmd == "mode auto" { return [parse_mode("auto"),heating,cooling]; }
    log("unknown command");
    [mode,heating,cooling]
}
