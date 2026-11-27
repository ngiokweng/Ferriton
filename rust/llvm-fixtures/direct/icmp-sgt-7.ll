define i1 @f(i7 %x, i7 %y) {
entry:
 %v = icmp sgt i7 %x, %y
 ret i1 %v
}
