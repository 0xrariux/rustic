local function adjust(temp,occupied)
    if not occupied and temp > 10 then mark(0); return 0
    elseif temp < 19 then mark(1); return 19 - temp
    elseif temp > 25 then mark(2); return 25 - temp
    else mark(3); return 0 end
end
return function(a)
    local sum = 0
    for i=0,255 do sum = sum + adjust(a[2*i+1], a[2*i+2] ~= 0) end
    return sum
end
