define i8 @f(i8 %x, i8 %y) {
entry:
 %c = icmp eq i8 %x, %y
 %v = select i1 %c, i8 %x, i8 %y
 ret i8 %v
}
