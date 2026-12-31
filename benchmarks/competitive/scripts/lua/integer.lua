local function run(x)
    for i=0,99 do x = (109*x + 89 + i) % 65521 end
    return x
end
return run
