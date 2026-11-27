define i1 @f(i1 %x, i1 %y) {
entry:
 %v = sdiv i1 %x, %y
 ret i1 %v
}
