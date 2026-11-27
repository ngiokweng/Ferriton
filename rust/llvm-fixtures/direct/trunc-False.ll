define i1 @f(i16 %x, i16 %y) {
entry:
 %v = trunc i16 %x to i1
 ret i1 %v
}
