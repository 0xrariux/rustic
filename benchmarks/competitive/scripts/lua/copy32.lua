return function(xs,n)
    local sum,count = 0,0
    for i=1,n do
        local x = xs[i]
        if x ~= 0 then sum = sum + x; count = count + 1 end
    end
    return sum,count
end
