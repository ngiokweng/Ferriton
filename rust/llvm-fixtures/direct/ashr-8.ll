define i8 @f(i8 %x, i8 %y) {
entry:
 %v = ashr i8 %x, %y
 ret i8 %v
}
