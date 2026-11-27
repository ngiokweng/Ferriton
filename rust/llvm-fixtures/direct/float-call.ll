declare float @other()
define float @f() { %v = call float @other()
ret float %v }