local function at(xs,n,i)
    if i < n then return xs[i+1] end
end
local function pair(xs,n)
    local a = at(xs,n,0)
    if a == nil then return end
    local b = at(xs,n,1)
    if b == nil then return end
    return a,b
end
local function checked(x,i)
    mark(i);
    if x == 0 then return 2,i end
    return 0,x
end
local function total(xs,n)
    local x,y = pair(xs,n)
    if x == nil then return 1,0 end
    local c,a = checked(x,0)
    if c ~= 0 then return c,a end
    local d,b = checked(y,1)
    if d ~= 0 then return d,b end
    return 0,a+b
end
return function(xs,n) return total(xs,n) end
