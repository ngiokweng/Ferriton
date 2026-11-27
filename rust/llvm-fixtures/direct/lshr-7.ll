define i7 @f(i7 %x, i7 %y) {
entry:
 %v = lshr i7 %x, %y
 ret i7 %v
}
