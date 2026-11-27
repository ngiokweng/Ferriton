define i8 @f(i8 %x, i8 %y) {
entry:
 %v = shl i8 %x, %y
 ret i8 %v
}
