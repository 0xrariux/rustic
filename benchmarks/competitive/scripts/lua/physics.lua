local function run(x)
    local v = 0.0
    for i=1,64 do
        v = 0.875*v + 0.0625*(0.5-x)
        x = x + 0.125*v
    end
    return x
end
return run
