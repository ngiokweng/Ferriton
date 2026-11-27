define i32 @f(i32 %x, i32 %y) {
entry:
 %v = shl i32 %x, %y
 ret i32 %v
}
