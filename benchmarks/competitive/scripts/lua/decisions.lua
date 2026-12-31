local function adjust(temp,occupied)
    if not occupied and temp > 10 then return 0
    elseif temp < 19 then return 19 - temp
    elseif temp > 25 then return 25 - temp
    else return 0 end
end
return adjust
