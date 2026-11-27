define i8 @f(i8 %x, i8 %y) {
entry:
 %v = select i1 true, i8 %x, i8 %y
 ret i8 %v
}
