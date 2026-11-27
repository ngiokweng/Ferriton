define i1 @f(i128 %x, i128 %y) {
entry:
 %v = icmp ugt i128 %x, %y
 ret i1 %v
}
