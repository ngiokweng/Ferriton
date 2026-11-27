define i1 @f(i512 %x, i512 %y) {
entry:
 %v = icmp ule i512 %x, %y
 ret i1 %v
}
