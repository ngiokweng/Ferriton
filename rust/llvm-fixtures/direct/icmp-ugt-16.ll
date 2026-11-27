define i1 @f(i16 %x, i16 %y) {
entry:
 %v = icmp ugt i16 %x, %y
 ret i1 %v
}
