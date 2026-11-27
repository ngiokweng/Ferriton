define i1 @f(i8 %x, i8 %y) {
entry:
 %a = icmp eq i8 %x, %y
 %b = icmp ugt i8 %x, %y
 %v = xor i1 %a, %b
 ret i1 %v
}
