# Symbols of a Julia file.
#
# Definitions:
#   type Shape
#   class Point
#   function norm
#   macro twice
#
# Not found, because the syntax gives the name no scope of its own:
# the module `Shapes`, the constant `UNIT`, and the function `scaled`
# in its short form.
module Shapes
#   constant UNIT
#   type Shape
#   class Point
#   function norm
#   function scaled
#   macro twice
module Shapes

const UNIT = 1.0

abstract type Shape end

struct Point <: Shape
    x::Float64
    y::Float64
end

function norm(p::Point)
    return p.x^2 + p.y^2
end

scaled(value) = value * UNIT

macro twice(ex)
    return :(2 * $ex)
end

end
