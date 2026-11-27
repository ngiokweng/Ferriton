define i32 @f(i32 %x, i32 %y) {
entry:
 %v = urem i32 %x, %y
 ret i32 %v
}
