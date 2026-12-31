local function adjust(temp,occupied)
    if not occupied and temp > 10 then mark(0); return 0
    elseif temp < 19 then mark(1); return 19 - temp
    elseif temp > 25 then mark(2); return 25 - temp
    else mark(3); return 0 end
end
return adjust
