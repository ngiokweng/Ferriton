define i32 @f(i32 %x, i32 %y) {
entry:
 %v = lshr i32 %x, %y
 ret i32 %v
}
