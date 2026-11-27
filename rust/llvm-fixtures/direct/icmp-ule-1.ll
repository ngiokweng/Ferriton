define i1 @f(i1 %x, i1 %y) {
entry:
 %v = icmp ule i1 %x, %y
 ret i1 %v
}
