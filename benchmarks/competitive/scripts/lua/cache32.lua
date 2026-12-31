local xs = {0, 7936, 15855, 23774, 31693, 0, 47531, 55450, 63369, 5767, 0, 21605, 29524, 37443, 45362, 0, 61200, 3598, 11517, 19436, 0, 35274, 43193, 51112, 59031, 0, 9348, 17267, 25186, 33105, 0, 48943}
return function(n)
    local sum,count = 0,0
    for i=1,n do
        local x = xs[i]
        if x ~= 0 then sum = sum + x; count = count + 1 end
    end
    return sum,count
end
