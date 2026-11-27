define i1 @f(i8 %x, i8 %y) {
entry:
 %v = icmp sge i8 %x, %y
 ret i1 %v
}
