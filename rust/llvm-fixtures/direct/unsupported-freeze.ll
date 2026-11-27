define i8 @f(i8 %x, i8 %y) {
entry:
 %v = freeze i8 %x
 ret i8 %v
}
