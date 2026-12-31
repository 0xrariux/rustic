local function run(x)
    for i=0,99 do x = (109*x + 89 + i) % 65521 end
    return x
end
return function(a)
    local sum = 0
    for i=0,255 do sum = sum + run(a[i+1]) end
    return sum
end
