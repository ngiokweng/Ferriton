define i1 @f(i8 %x, i8 %y) {
entry:
 %v = icmp eq i8 %x, %y
 ret i1 %v
}
